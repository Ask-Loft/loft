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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::guards::{self, Action, Breach, Facts, File, Level, Place, Response, Rule};
use yardlog::modes::{Mode, Modes};
use yardlog::{Agent, Time, YardLog, identity};
use yardlog_store::home::Home;

use super::args::{Beyond, DEFAULT_PORT};
use super::branch::{Branch, log_of};
use super::consult::Commit;
use super::{event, totals, working_tree};

pub use after::{Before, after, before, shell_call};
pub use facts::level;

/// A breach of a rule, the level of the repository it was made in, and whether the action was
/// already made when the guard judged it.
pub struct Judged {
    pub breach: Breach,
    pub level: Level,
    pub made: bool,
}

impl Judged {
    /// What the guard does with the breach at its level: only keep it, where it was already made.
    pub fn response(&self) -> Response {
        if self.made {
            Response::Record
        } else {
            self.level.respond(&self.breach)
        }
    }

    /// The `guard` event of the breach, of `agent` in `dir` at `at`: its rule, the agent's mode,
    /// what the guard did and at which level, and the breach in words.
    pub fn event(&self, agent: &Agent, dir: &Path, at: Time) -> Value {
        let mut event = event::agent_event(agent, &dir.display().to_string(), "guard", at);
        event["rule"] = json!(self.breach.rule.name());
        event["mode"] = json!(self.breach.mode.name());
        event["response"] = json!(self.response().name());
        event["level"] = json!(self.level.name());
        event["message"] = json!(self.breach.message());
        event
    }

    /// The output of a hook before a tool call, which Claude Code and Codex read alike: a
    /// denial with the breach's words, or the words as context; none where it is only kept.
    pub fn before_tool(&self) -> Option<Value> {
        let message = self.breach.message();
        match self.response() {
            Response::Refuse => Some(json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": message,
            }})),
            Response::Tell => Some(json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "additionalContext": message,
            }})),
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

/// What a hook sees an agent start, before any fact is read: an edit of files by their paths, a
/// `git commit`, or the end of a main agent's turn.
pub enum Call {
    Edit(Vec<PathBuf>),
    Commit(Commit),
    TurnEnd { kept_going: bool },
}

/// The breach that `call` of `agent`, made in `dir`, makes, judged in the agent's working tree,
/// or for a commit in the tree it commits in; none where Yard Log there is not open.
pub fn judge_call(agent: &Agent, dir: &Path, call: Call) -> Option<Judged> {
    if matches!(call, Call::TurnEnd { kept_going: true }) {
        return None;
    }
    let home = Home::from_env();
    let (log, root, action) = match call {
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
/// it would not hold; none where git cannot tell.
fn commit_action(root: &Path, commit: &Commit) -> Option<Action> {
    let git = GitCommand::default();
    let dir = Path::new(&commit.dir);
    let held = git.held(dir, &commit.committing).ok()?;
    let files: Vec<File> = held.paths.iter().map(|path| File::relative(path)).collect();
    let places: Vec<Place> = files.iter().map(File::place).collect();
    // A commit of `spec/` and other files breaks its rule whatever it leaves behind, and where git
    // cannot tell what is left behind, that rule alone goes unasked: the gate still stands.
    let left_behind = if places.contains(&Place::Spec) && !places.contains(&Place::Elsewhere) {
        git.left_behind(root, &held).unwrap_or_default()
    } else {
        Vec::new()
    };
    Some(Action::Commit { files, left_behind })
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
    if actions.iter().all(Action::inert) {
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
        let facts = Facts { gate, plans };
        actions
            .iter()
            .filter_map(|action| guards::judge(mode, action, facts))
            .collect::<Vec<Breach>>()
    };
    let mut mode = replayed.mode;
    let mut breaches = judged_with(mode, read);
    // Spec ends once `spec/` is clean, though no event said so, as for edits heard before the
    // hooks answered. Git is asked only where `spec` breaks a rule: every rule `build` holds an
    // action to, `spec` holds it to as well.
    if mode == Mode::Spec && !breaches.is_empty() && spec_clean(root) {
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
        .map(|breach| Judged {
            breach,
            level,
            made: false,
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
    Some((log, branch.place().tree.clone()))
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

/// What a session's event log tells a guard of an agent.
struct Replayed {
    mode: Mode,
    warned_in_stage: bool,
}

/// The mode `agent` is in, as its session's event log in the machine's home gives it and then
/// the events its adapter still holds, and whether it was warned of a build with no approved
/// plan in its working stage of `log`, or while it has none. A held event the event log already
/// holds, one being posted that the page server kept, is heard once, where the log has it. A
/// held warning was given in the working stage, since the page server has not yet placed it.
fn replay(agent: &Agent, log: &YardLog) -> Replayed {
    let key = identity::session_key(&agent.host, &agent.session);
    let stage = log
        .working_stage(agent, None)
        .map(|stage| stage.to_string());
    let mut modes = Modes::default();
    let mut warned_in_stage = false;
    let mut logged = BTreeSet::new();
    let mut hear = |event: &event::Event, in_stage: bool| {
        if let Some(input) = super::modes::input(event) {
            modes.apply(&event.agent(), input, event.at);
        }
        warned_in_stage |= event.kind == "guard"
            && event.posted["rule"] == Rule::BuildWithoutPlan.name()
            && event.agent() == *agent
            && in_stage;
    };
    if let Some(home) = Home::from_env() {
        totals::replay(&home, &key, |kept| {
            logged.insert(heard_as(&kept.event));
            hear(&kept.event, kept.stage == stage.as_deref());
        });
    }
    let held = super::codex::held(agent);
    for event in held.iter().filter_map(|held| event::Event::read(held).ok()) {
        if !logged.contains(&heard_as(&event)) {
            hear(&event, true);
        }
    }
    Replayed {
        mode: modes.mode(agent),
        warned_in_stage,
    }
}

/// What tells one event of a session from another as the mode machine hears it: its time, its
/// kind, its agent, the tool call it names and the answer it gives.
fn heard_as(event: &event::Event) -> String {
    format!(
        "{} {} {:?} {} {}",
        event.at,
        event.kind,
        event.agent(),
        event.posted["call"],
        event.posted["changed"]
    )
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
