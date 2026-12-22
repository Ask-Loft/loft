//! The guards where an agent acts (the Features "Guard each mode" and "Choose how strictly the
//! guards act"): the hooks hand a [`Call`] of an agent to [`judge_call`], and `loft yard write`
//! its actions to [`judge`], which reads the agent's mode from its session's event log, then from
//! the events its adapter still holds, in `build` where git says `spec/` is clean, and the facts
//! from Yard Log, the tree and git, asks `yardlog::guards` which rule each action breaks,
//! and gives each breach with what the repository's level makes of it. A guard acts only on a
//! branch whose Yard Log is open, never on facts it could not read, and reads no fact for an
//! action that no rule can break.

mod after;
mod facts;
mod replay;

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::guards::{self, Action, Breach, Facts, File, Place};
use yardlog::log::Root;
use yardlog::modes::Mode;
use yardlog::strictness::{Level, Response};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::Home;

use super::consult::{Commit, Word, loft_args};
use super::event;
use crate::yard::args::{Beyond, DEFAULT_PORT};
use crate::yard::branch::{Branch, log_of};
use crate::yard::working_tree;
use replay::replay;

pub use after::{Before, Watched, after, before, shell_call};
pub use facts::{has_state_root, level, state_root_at};

/// A breach of a rule, the level of the repository it was made in, and, where the guard judged
/// a commit already made, that commit.
pub struct Judged {
    pub breach: Breach,
    pub level: Level,
    pub commit: Option<String>,
}

impl Judged {
    /// What the guard does with the breach at its level: only keep it, where it was already made.
    pub fn response(&self) -> Response {
        if self.commit.is_some() {
            Response::Record
        } else {
            self.level.respond(&self.breach)
        }
    }

    /// The `guard` event of the breach, of `agent` in `dir` at `at`: its rule, the agent's mode,
    /// what the guard did and at which level, the breach in words, and the commit it made, by
    /// which the page keeps a commit two calls found as one breach.
    pub fn event(&self, agent: &Agent, dir: &Path, at: Time) -> Value {
        let mut event = event::agent_event(agent, &dir.display().to_string(), "guard", at);
        event["rule"] = json!(self.breach.rule.name());
        event["mode"] = json!(self.breach.mode.name());
        event["response"] = json!(self.response().name());
        event["level"] = json!(self.level.name());
        event["message"] = json!(self.breach.message());
        if let Some(commit) = &self.commit {
            event["commit"] = json!(commit);
        }
        event
    }

    /// The output of a hook before a tool call, which Claude Code and Codex read alike: a
    /// denial with the breach's words, or the words as context; none where it is only kept.
    pub fn before_tool(&self) -> Option<Value> {
        let message = self.breach.message();
        match self.response() {
            Response::Refuse => Some(denial(&message)),
            Response::Tell => Some(context("PreToolUse", &message)),
            Response::Record => None,
        }
    }

    /// The output of a hook as a turn would end, which Claude Code and Codex read alike: the
    /// turn kept going with the breach's words where the guard refuses its end. Each adapter
    /// gives its host's words for a breach it only tells of.
    pub fn before_stop(&self) -> Option<Value> {
        (self.response() == Response::Refuse)
            .then(|| json!({"decision": "block", "reason": self.breach.message()}))
    }
}

/// The output of a hook before a tool call that denies the call for `reason`, which Claude Code
/// and Codex read alike.
pub fn denial(reason: &str) -> Value {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
}

/// The output of a hook of `event` that gives the agent `text` as context, which Claude Code and
/// Codex read alike.
pub fn context(event: &str, text: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}})
}

/// What a hook sees an agent start, before any fact is read: an edit of files by their paths, a
/// `git commit`, the end of a main agent's turn, or any other tool call, which only the pause of
/// an Assembly holds.
pub enum Call {
    Edit(Vec<PathBuf>),
    Commit(Commit),
    TurnEnd { kept_going: bool },
    Tool,
}

/// The calls of Yard's tools a pause lets through, as the Claude Code mod names them: the read,
/// and `yard_assembly` with the action `resume`.
const READ_TOOL: &str = "mcp__loft__yard_read";
const ASSEMBLY_TOOL: &str = "mcp__loft__yard_assembly";

/// The commands a pause lets through, by the words `loft` is given before any option's value.
const LET_THROUGH: [&[&str]; 2] = [&["yard", "read"], &["yard", "assembly", "resume"]];

/// Whether the tool `tool`, called with `input`, only reads Yard Log or resumes the Assembly, so
/// that a pause lets it through.
pub fn reads_or_resumes_tool(tool: &str, input: &Value) -> bool {
    tool == READ_TOOL || (tool == ASSEMBLY_TOOL && input["action"] == "resume")
}

/// Whether each command of a shell call runs `loft yard read` or `loft yard assembly resume`,
/// so that a pause lets the call through.
pub fn reads_or_resumes(commands: &[Vec<Word>]) -> bool {
    let mut run = commands.iter().filter(|words| !words.is_empty()).peekable();
    run.peek().is_some()
        && run.all(|words| {
            loft_args(words).is_some_and(|args| {
                let named: Vec<&str> = args
                    .iter()
                    .filter(|word| !word.text.starts_with('-'))
                    .map(|word| word.text.as_str())
                    .collect();
                LET_THROUGH.iter().any(|through| named.starts_with(through))
            })
        })
}

/// Whether the worktree at or above `dir` holds a `.yard/` directory, read on disk with no
/// process: a tool call no other rule holds is judged only where Yard Log may be an Assembly's.
fn holds_yard(dir: &Path) -> bool {
    for each in dir.ancestors() {
        if each.join(".yard").is_dir() {
            return true;
        }
        if each.join(".git").exists() {
            return false;
        }
    }
    false
}

/// The breach that `call` of `agent`, made in `dir`, makes, judged in the agent's working tree,
/// or for a commit in the tree it commits in; none where Yard Log there is not open.
pub fn judge_call(agent: &Agent, dir: &Path, call: Call) -> Option<Judged> {
    if matches!(call, Call::TurnEnd { kept_going: true }) {
        return None;
    }
    let home = Home::from_env();
    let (log, root, action) = match call {
        Call::Tool => {
            let tree =
                working_tree::resolve(home.as_ref(), agent, dir).unwrap_or_else(|_| dir.to_owned());
            // Only a pause holds a tool call, so only a paused Assembly's Yard Log reads further
            // than its root.
            let (_, root) = root_at(&tree)?;
            root.assembly.as_ref()?.open_pause()?;
            let (log, root) = open_log(None, agent, &tree)?;
            log.assembly()?.open_pause()?;
            (log, root, Action::ToolCall)
        }
        Call::Edit(paths) => {
            let (log, root) = open_log(home.as_ref(), agent, dir)?;
            let files = paths.iter().map(|path| file_at(&root, path)).collect();
            (log, root, Action::Edit(files))
        }
        Call::Commit(commit) => {
            let (log, root) = open_log(None, agent, Path::new(&commit.dir))?;
            let action = commit_action(&root, &commit)?;
            (log, root, action)
        }
        Call::TurnEnd { kept_going } => {
            let (log, root) = open_log(home.as_ref(), agent, dir)?;
            (log, root, Action::TurnEnd { kept_going })
        }
    };
    judge(agent, (&log, &root), &[action], false).pop()
}

/// The commit `commit` makes in the worktree whose top is `root`: the files it would hold and,
/// where it holds files under `spec/` alone, those of `spec/` whose content in the working tree
/// it would not hold and those git ignores there; none where git cannot tell.
fn commit_action(root: &Path, commit: &Commit) -> Option<Action> {
    let git = GitCommand::default();
    let dir = Path::new(&commit.dir);
    let held = git.held(dir, &commit.committing).ok()?;
    let files: Vec<File> = held.paths.iter().map(|path| File::relative(path)).collect();
    // A commit of `spec/` and other files breaks its rule whatever it leaves behind, and where git
    // cannot tell what is left behind, that rule alone goes unasked: the gate still stands.
    let places: Vec<Place> = files.iter().map(File::place).collect();
    let (left_behind, ignored) =
        if places.contains(&Place::Spec) && !places.contains(&Place::Elsewhere) {
            (
                git.left_behind(root, &held).unwrap_or_default(),
                git.ignored_under_spec(root).unwrap_or_default(),
            )
        } else {
            (Vec::new(), Vec::new())
        };
    Some(Action::Commit {
        files,
        left_behind,
        ignored,
    })
}

/// The breaches of `actions` of `agent`, in the worktree whose top is `root` and whose open Yard
/// Log is `log`, with what the repository's level makes of each; `viewed` where the write that
/// holds them records a `spec-change` view of the tree as it now stands. Every fact is read
/// once for all the actions, and none where no rule can break any of them.
pub fn judge(
    agent: &Agent,
    (log, root): (&YardLog, &Path),
    actions: &[Action],
    viewed: bool,
) -> Vec<Judged> {
    let judged = judge_each(agent, (log, root), actions, viewed);
    judged.into_iter().map(|(_, judged)| judged).collect()
}

/// The breaches [`judge`] gives, each with the place of its action among `actions`.
fn judge_each(
    agent: &Agent,
    (log, root): (&YardLog, &Path),
    actions: &[Action],
    viewed: bool,
) -> Vec<(usize, Judged)> {
    let paused = log
        .assembly()
        .is_some_and(|assembly| assembly.open_pause().is_some());
    if !paused && actions.iter().all(Action::inert) {
        return Vec::new();
    }
    let replayed = replay(agent, log);
    // Only a commit of `spec/` and the rules of `spec` read where the gate stands.
    let commits_spec = actions
        .iter()
        .any(|action| matches!(action, Action::Commit { .. }) && !action.inert());
    let read = facts::Read {
        root: !viewed && (replayed.mode == Mode::Spec || commits_spec),
        checks: commits_spec,
    };
    let plans = facts::plans(log, agent, replayed.warned_in_stage);
    let judged_with = |mode, read| {
        let mut gate = facts::gate(log, root, read);
        gate.view_at_root |= viewed;
        let facts = Facts {
            gate,
            plans,
            assembly: log.assembly(),
        };
        actions
            .iter()
            .enumerate()
            .filter_map(|(at, action)| Some((at, guards::judge(mode, action, facts)?)))
            .collect::<Vec<(usize, Breach)>>()
    };
    let mut mode = replayed.mode;
    let mut breaches = judged_with(mode, read);
    // Spec ends once `spec/` is clean, though no event said so, as for edits heard before the
    // hooks answered. Git is asked only where `spec` breaks a rule: every rule `build` holds an
    // action to, `spec` holds it to as well. No rule over a commit reads the mode.
    let reads_mode = |at: &usize| !matches!(actions[*at], Action::Commit { .. });
    if mode == Mode::Spec && breaches.iter().map(|(at, _)| at).any(reads_mode) && spec_clean(root) {
        mode = Mode::Build;
        breaches = judged_with(mode, read);
    }
    if breaches.is_empty() {
        return Vec::new();
    }
    // A refusal in `spec` names the steps of the gate still to take, the checks among them.
    if mode == Mode::Spec && !read.checks {
        breaches = judged_with(
            mode,
            facts::Read {
                checks: true,
                ..read
            },
        );
    }
    let (level, _) = level(root);
    breaches
        .into_iter()
        .map(|(at, breach)| {
            let judged = Judged {
                breach,
                level,
                commit: None,
            };
            (at, judged)
        })
        .collect()
}

/// The branch's open Yard Log for the agent's working tree from `dir`, or for `dir` itself
/// where no home is given, and that worktree's top.
fn open_log(home: Option<&Home>, agent: &Agent, dir: &Path) -> Option<(YardLog, PathBuf)> {
    let tree = working_tree::resolve(home, agent, dir).unwrap_or_else(|_| dir.to_owned());
    let branch = Branch::locate(&tree, Beyond { port: DEFAULT_PORT }).ok()?;
    let held = branch.store.read().ok()?;
    let log = log_of(&held)
        .filter(|log| log.root.closed.is_none())?
        .clone();
    Some((log, branch.tree().to_owned()))
}

/// The branch checked out at `dir` with its Yard Log's root, read alone, so that a hook that asks
/// only what the root holds reads no stage file. Git is asked only where the worktree holds
/// `.yard/`, and Yard Log is read only where the branch has one, so that its lock is made nowhere
/// else.
pub fn root_at(dir: &Path) -> Option<(Branch, Root)> {
    if !holds_yard(dir) {
        return None;
    }
    let branch = Branch::locate(dir, Beyond { port: DEFAULT_PORT }).ok()?;
    if !branch.store.folder().is_dir() {
        return None;
    }
    match branch.store.read_root() {
        Ok(Some(Ok(root))) => Some((branch, root)),
        _ => None,
    }
}

/// The line that tells an agent, as its session starts in the worktree whose top is `root`,
/// that `loft.guards` holds an unknown value, where it does.
pub fn unknown_level(root: &Path) -> Option<String> {
    let (_, unknown) = level(root);
    unknown.map(|value| {
        format!(
            "`loft.guards` is `{value}`, which is none of `enforce`, `warn` and `record`; the guards act as at `enforce`."
        )
    })
}

/// Whether git says the `spec/` of the worktree whose top is `root` holds no change.
fn spec_clean(root: &Path) -> bool {
    super::spec_state::changed(None, root).is_some_and(|(_, changed)| !changed)
}

/// The file at `path`, placed against the tree whose top is `root`, both by their real paths:
/// a file not yet written by the real path of its nearest directory that is.
fn file_at(root: &Path, path: &Path) -> File {
    File::at(&real(root), &real(path))
}

/// `path` with its nearest part that exists resolved on disk, and the rest kept as written.
fn real(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(resolved) = base.canonicalize() {
            let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
            return resolved.join(rest);
        }
    }
    path.to_owned()
}
