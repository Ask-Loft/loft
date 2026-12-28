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
mod following;
mod replay;
mod stop;

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::guards::{self, Action, Breach, Facts, File, Place, SubPart};
use yardlog::log::Root;
use yardlog::modes::Mode;
use yardlog::strictness::{Level, Response};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::Home;

use super::consult::{Brings, Commit, Word, loft_args};
use super::event;
use crate::yard::args::{Beyond, DEFAULT_PORT};
use crate::yard::branch::{Branch, log_of};
use crate::yard::working_tree::{self, real};
use following::Seen;
use replay::replay;

pub use after::{Before, Watched, after, before, shell_call};
pub use facts::{has_state_root, level, state_root, state_root_at};
pub use replay::{HEARD_AFTER, Held, Pending, Subject, logged_so_far};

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

    /// Whether the guard refuses what it judged.
    pub fn refuses(&self) -> bool {
        self.response() == Response::Refuse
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
}

/// What a hook sees an agent start, before any fact is read: an edit of files by their paths, a
/// `git commit`, a `git commit` that concludes a merge, a cherry-pick or a revert stopped in its
/// tree, a shell call that runs a rebase, a merge or a pull, with the rest of the call judged after
/// it, the end of a main agent's turn, or any other tool call, which only the pause of an Assembly
/// holds.
pub enum Call {
    Edit(Vec<PathBuf>),
    Commit(Commit),
    Concludes(Commit),
    Follow(Vec<Brings>, Box<Self>),
    TurnEnd { kept_going: bool },
    Tool,
}

/// The commands a pause lets through, by the words `loft` is given before any option's value.
const LET_THROUGH: [&[&str]; 2] = [&["yard", "read"], &["yard", "assembly", "resume"]];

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
        if working_tree::is_top(each) {
            return false;
        }
    }
    false
}

/// The breach that `call` of `subject`'s agent, made in `dir`, makes, judged in the agent's
/// working tree, or for a commit, a rebase, a merge or a pull in the tree it runs in; none where
/// Yard Log there is not open. A rebase, a merge or a pull that brings an Assembly's base is
/// judged first, and where it breaks no rule, the call's commit, or else the call itself. A commit
/// whose action cannot be read, or that no rule over `spec/` holds, is judged as any tool call
/// is, so that a pause holds it all the same.
pub fn judge_call(subject: Subject, dir: &Path, call: Call) -> Option<Judged> {
    judge_after(subject, dir, call, Vec::new())
}

/// What [`judge_call`] gives, reading again none of the worktrees in `seen`, those an earlier
/// judge of the same shell call located.
fn judge_after(subject: Subject, dir: &Path, call: Call, mut seen: Vec<Seen>) -> Option<Judged> {
    let agent = subject.agent;
    if matches!(call, Call::TurnEnd { kept_going: true }) {
        return None;
    }
    let home = Home::from_env();
    let (log, root, action) = match call {
        Call::Tool => return paused(subject, home.as_ref(), dir, &mut seen),
        Call::Edit(paths) => {
            let (log, root) = open_log(home.as_ref(), agent, dir)?;
            let files = paths.iter().map(|path| file_at(&root, path)).collect();
            (log, root, Action::Edit(files))
        }
        // A commit that no rule over `spec/` can judge is still a tool call, which a pause holds.
        Call::Commit(commit) => {
            // A pause where the agent works holds a commit it would make in another tree, too.
            if let Some(paused) = paused(subject, home.as_ref(), dir, &mut seen) {
                return Some(paused);
            }
            let (log, root) = committed_in(agent, &mut seen, &commit)?;
            let action = commit_action(&root, &commit).unwrap_or(Action::ToolCall);
            (log, root, action)
        }
        Call::Concludes(commit) => {
            if let Some(paused) = paused(subject, home.as_ref(), dir, &mut seen) {
                return Some(paused);
            }
            let (log, root) = committed_in(agent, &mut seen, &commit)?;
            let action = stop::concluded(&log, &root, &commit).unwrap_or(Action::ToolCall);
            (log, root, action)
        }
        Call::TurnEnd { kept_going } => {
            let (log, root) = open_log(home.as_ref(), agent, dir)?;
            (log, root, Action::TurnEnd { kept_going })
        }
        Call::Follow(brought, rest) => {
            let (judged, seen) = following::judged(subject, &brought);
            return judged.or_else(|| judge_after(subject, dir, *rest, seen));
        }
    };
    judge(subject, (&log, &root), &[action], false).pop()
}

/// The breach any tool call of `subject`'s agent makes while the Assembly it works in, from `dir`,
/// is paused, its worktree taken from `seen` where an earlier judge of the same shell call located
/// it, and kept there for the next. Only a paused Assembly's Yard Log reads further than its root.
fn paused(
    subject: Subject,
    home: Option<&Home>,
    dir: &Path,
    seen: &mut Vec<Seen>,
) -> Option<Judged> {
    let agent = subject.agent;
    let tree = working_tree::resolve(home, agent, dir).unwrap_or_else(|_| dir.to_owned());
    let at = Seen::take(seen, &tree);
    if !at.paused() {
        seen.push(at);
        return None;
    }
    let (log, root) = at.into_open()?;
    log.assembly()?.open_pause()?;
    judge(subject, (&log, &root), &[Action::ToolCall], false).pop()
}

/// The open Yard Log of the tree `commit` commits in, and its top: one of `seen`, which an earlier
/// judge of the same shell call located, or else located.
fn committed_in(
    agent: &Agent,
    seen: &mut Vec<Seen>,
    commit: &Commit,
) -> Option<(YardLog, PathBuf)> {
    let at = Path::new(&commit.dir);
    match Seen::find(seen, at) {
        Some(found) => found.into_open(),
        None => open_log(None, agent, at),
    }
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

/// The breaches of `actions` of `subject`'s agent, in the worktree whose top is `root` and whose
/// open Yard Log is `log`, with what the repository's level makes of each; `viewed` where the
/// write that holds them records a `spec-change` view of the tree as it now stands. Every fact is
/// read once for all the actions, and none where no rule can break any of them.
pub fn judge(
    subject: Subject,
    (log, root): (&YardLog, &Path),
    actions: &[Action],
    viewed: bool,
) -> Vec<Judged> {
    let judged = judge_each(subject, (log, root), actions, viewed);
    judged.into_iter().map(|(_, judged)| judged).collect()
}

/// The breaches [`judge`] gives, each with the place of its action among `actions`.
fn judge_each(
    subject: Subject,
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
    let replayed = replay(subject, log);
    // No rule over a commit or a follow of the base reads the mode.
    let reads_mode =
        |action: &Action| !matches!(action, Action::Commit { .. } | Action::FollowBase(_));
    if paused && actions.iter().all(Action::held_by_pause) {
        // The pause holds each, wherever the gate and the plans stand, so neither is read.
        let ended = replayed.mode == Mode::Spec && actions.iter().any(reads_mode);
        let ended = ended && spec_clean(root);
        let mode = if ended { Mode::Build } else { replayed.mode };
        let facts = Facts {
            assembly: log.assembly(),
            ..Facts::default()
        };
        let held = actions.iter().enumerate();
        let held = held.filter_map(|(at, action)| Some((at, guards::judge(mode, action, facts)?)));
        return leveled(held.collect(), root);
    }
    let read = facts::Read::of(actions, replayed.mode, viewed);
    let plans = facts::plans(log, subject.agent, replayed.warned_in_stage);
    let stopped = stop::stopped(log, root, actions, replayed.mode == Mode::Spec);
    let part = SubPart::of(log);
    let judged_with = |mode, read| {
        let mut gate = facts::gate(log, root, read);
        gate.view_at_root |= viewed;
        let facts = Facts {
            gate,
            plans,
            assembly: log.assembly(),
            stopped: stopped.as_ref().map(stop::BaseStop::facts),
            part: part.as_ref(),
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
    // hooks answered, and does not hold an Assembly's agent outside Specify while it resolves a
    // stopped rebase or merge of its base; at Specify, `spec` is the agent's own, and the stop
    // lifts only its rule over the files git holds as unmerged. Git is asked only where `spec`
    // breaks a rule: every rule `build` holds an action to, `spec` holds it to as well.
    let of_mode =
        |breaches: &[(usize, Breach)]| (breaches.iter()).any(|(at, _)| reads_mode(&actions[*at]));
    if mode == Mode::Spec
        && of_mode(&breaches)
        && (stop::resolving(log, root, stopped.as_ref()) || spec_clean(root))
    {
        mode = Mode::Build;
        breaches = judged_with(mode, read);
    }
    if breaches.is_empty() {
        return Vec::new();
    }
    // A refusal in `spec` names the steps of the gate still to take, the checks among them.
    if mode == Mode::Spec && !read.checks && of_mode(&breaches) {
        breaches = judged_with(
            mode,
            facts::Read {
                checks: true,
                ..read
            },
        );
    }
    leveled(breaches, root)
}

/// `breaches`, each with the place of its action, with what the level of the repository at `root`
/// makes of them.
fn leveled(breaches: Vec<(usize, Breach)>, root: &Path) -> Vec<(usize, Judged)> {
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
    let log = opened(&branch)?;
    Some((log, branch.tree().to_owned()))
}

/// `branch`'s Yard Log, where it is open.
fn opened(branch: &Branch) -> Option<YardLog> {
    let held = branch.store.read().ok()?;
    log_of(&held)
        .filter(|log| log.root.closed.is_none())
        .cloned()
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
