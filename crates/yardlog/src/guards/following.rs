//! The rules that hold a rebase, a merge or a pull of an Assembly's base (the Feature "Follow the
//! base"): an Assembly follows its base at Order, and at Build between two tasks, never in the
//! middle of one, so that one is refused while a task is active, naming it; between two tasks a
//! move that changes what the intent or the approved spec diff agreed waits on the person, so that
//! one is refused, naming the nodes it changes, and so is one whose move cannot be measured before
//! it runs, whatever the person chose, saying how to make it measurable; as at Specify, QA and
//! Ship, where a rebase would undo an approval or QA's proof, so that one is refused unless the
//! person answered a base-move question with a rebase for what it brings or a later commit, and one
//! git cannot measure whatever they answered, quoting git. Each refuses whatever the repository's
//! level, as the Assembly's other rules do.

use super::{Breach, Rule};
use crate::assembly::base_move::{REBASE, REBASE_AND_BACK, nodes};
use crate::log::YardLog;
use crate::modes::Mode;
use crate::record::assembly::Assembly;
use crate::record::body::{Body, TaskState, TouchedNode};
use crate::record::line::{BUILD, QA, SHIP, SPECIFY};

/// How a git command brings a revision into the branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integration {
    Rebase,
    Merge,
    /// A pull, which fetches before it merges or rebases.
    Pull,
}

impl Integration {
    /// The git command, as a refusal names it.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Rebase => "git rebase",
            Self::Merge => "git merge",
            Self::Pull => "git pull",
        }
    }
}

/// A rebase, a merge or a pull that brings an Assembly's base into its branch, with what the
/// guards read of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follow {
    pub by: Integration,
    /// The base, as the command names it.
    pub base: String,
    /// Whether an answer of the person to a base-move question chose a rebase for what it brings
    /// or a later commit of the base; never for a pull, which fetches before what it brings can
    /// be seen, nor where it is [`Follow::unseen`].
    pub chosen: bool,
    /// The tasks of the Assembly's Yard Log that are active, by any agent, as [`active_tasks`]
    /// names them.
    pub active: Vec<String>,
    /// Why what it brings, or its move, cannot be seen before it runs, where it cannot, a pull's
    /// own fetch apart.
    pub unseen: Option<Unseen>,
    /// The spec nodes of what the intent or the approved spec diff agreed that the move of the
    /// base the branch lacks changes, as measured at Build with no task active; none elsewhere.
    pub changes: Vec<TouchedNode>,
}

/// Why what a rebase or a merge brings, or its move, cannot be seen before it runs, so that no
/// answer of the person can be seen to choose it, nor its move be measured at Build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unseen {
    /// A fetch the same call runs first moves the base before the rebase or the merge reads it.
    Fetched,
    /// It names its revision by this word, which the guard cannot read: one the shell expands, or
    /// a branch checked out before once a checkout of the same call moved it.
    Unread(String),
    /// It brings a commit that the base as git last fetched it, by this name, does not hold, as
    /// the local base branch ahead of it does: its move is measured against that base alone.
    Unfetched(String),
    /// git cannot measure the move, for the reason it gives: it cannot say what the base or the
    /// branch tracks, whether the branch or the base holds the revision, or, at Build with no task
    /// active, what the base holds that the branch lacks, or give `spec/` at either end of it.
    Unmeasured(String),
}

/// Each task of `log` that is active, by any agent, as a refusal names it: by its id and its title.
#[must_use]
pub fn active_tasks(log: &YardLog) -> Vec<String> {
    (log.blocks())
        .filter_map(|block| match &block.current().body {
            Body::Task(task) if task.state == TaskState::Active => {
                Some(format!("`{}` (\"{}\")", block.id, task.title))
            }
            _ => None,
        })
        .collect()
}

/// The rule a follow of the base may break where `assembly` stands, its pause apart: at Build,
/// that a task is active; at Specify, QA or Ship, that the person did not choose a rebase for it.
/// None for a plain Yard Log, a shipped Assembly and any other station, such as Order, where an
/// Assembly follows its base freely, so that a guard reads nothing more of a follow there.
#[must_use]
pub fn follow_rule(assembly: Option<&Assembly>) -> Option<Rule> {
    let assembly = assembly.filter(|assembly| !assembly.merge_recorded())?;
    match assembly.current()?.station.as_str() {
        BUILD => Some(Rule::FollowBaseMidTask),
        SPECIFY | QA | SHIP => Some(Rule::FollowBaseUnasked),
        _ => None,
    }
}

/// The breach of `follow` by an agent in `mode` where it brings the base into the branch of
/// `assembly`: at Build while a task is active, or with none active where its move cannot be
/// measured, as a pull's or one [`Follow::unseen`] hides; at Specify, QA or Ship where git cannot
/// measure it; and, where the person did not choose a rebase for it, at Build where it changes
/// what was agreed and at Specify, QA or Ship. None for a plain Yard Log and a shipped Assembly.
pub(super) fn follow(mode: Mode, follow: &Follow, assembly: Option<&Assembly>) -> Option<Breach> {
    let rule = follow_rule(assembly)?;
    let station = &assembly?.current()?.station;
    let brings = format!(
        "`{}` would bring the base `{}` into the branch",
        follow.by.command(),
        follow.base
    );
    let (rule, what, steps) = match rule {
        Rule::FollowBaseMidTask if !follow.active.is_empty() => {
            let tasks = tasks(&follow.active);
            // Where git cannot tell what the command brings, any revision may be the base.
            let brings = match &follow.unseen {
                Some(Unseen::Unmeasured(reason)) => format!(
                    "`{}` may bring the base `{}` into the branch, since git cannot tell what it \
                     brings ({})",
                    follow.by.command(),
                    follow.base,
                    reason.trim_end_matches('.')
                ),
                _ => brings,
            };
            let what = format!(
                "{brings} while {tasks} is active, and an Assembly at Build follows its base \
                 between two tasks, never in the middle of one."
            );
            let mut steps = Vec::new();
            if let Some(Unseen::Unmeasured(_)) = &follow.unseen {
                steps.push(FIND_WHY.to_owned());
            }
            steps.push(format!(
                "Finish {tasks} first, and follow the base before the next task is made active."
            ));
            (Rule::FollowBaseMidTask, what, steps)
        }
        Rule::FollowBaseMidTask if follow.by == Integration::Pull || follow.unseen.is_some() => {
            let (why, steps) = unmeasured(follow);
            let what = format!(
                "{brings}, and its move cannot be measured before it runs{why}. An Assembly at \
                 Build asks the person before a move that changes what the intent or the approved \
                 spec diff agreed, so a move that cannot be measured against it is refused, \
                 whatever the person chose."
            );
            (Rule::FollowBaseUnasked, what, steps)
        }
        Rule::FollowBaseMidTask if !follow.changes.is_empty() && !follow.chosen => {
            let what = format!(
                "{brings}, and its move changes what the intent or the approved spec diff \
                 agreed: the spec nodes {}. An Assembly at Build asks the person before such a \
                 move, and the person has not chosen a rebase for it.",
                nodes(&follow.changes)
            );
            (Rule::FollowBaseUnasked, what, unasked(follow))
        }
        Rule::FollowBaseUnasked if matches!(follow.unseen, Some(Unseen::Unmeasured(_))) => {
            let (why, steps) = unmeasured(follow);
            let what = format!(
                "{brings} at `{station}`, where a rebase would undo an approval or QA's proof, \
                 and its move cannot be measured before it runs{why}, so no answer of the person \
                 can be seen to choose it."
            );
            (Rule::FollowBaseUnasked, what, steps)
        }
        Rule::FollowBaseUnasked if !follow.chosen => {
            let what = format!(
                "{brings} at `{station}`, where a rebase would undo an approval or QA's proof, \
                 and the person has not chosen a rebase for it."
            );
            (Rule::FollowBaseUnasked, what, unasked(follow))
        }
        _ => return None,
    };
    Some(Breach {
        rule,
        mode,
        what: what.into(),
        steps,
    })
}

/// The active tasks `active` names, as a sentence names them.
fn tasks(active: &[String]) -> String {
    match active {
        [one] => format!("the task {one}"),
        many => format!("the tasks {}", many.join(", ")),
    }
}

/// The step that makes a move git cannot measure measurable: finding why, by the reason it gives.
const FIND_WHY: &str = "Find why git cannot measure the move, as its reason says, and follow the \
                        base once it can.";

/// The steps that let `follow`, a rebase of the base, through where the person must choose it: at
/// Specify, QA or Ship, or at Build where its move changes what was agreed. Where what it brings
/// cannot be read before it runs, they first give the calls that let it be read, so that an answer
/// can be seen to choose it ([`read_first`]), as a base-move question can name only a commit of
/// the base as git last fetched it; then the person's answer to a base-move question.
fn unasked(follow: &Follow) -> Vec<String> {
    let mut steps = read_first(follow);
    steps.extend([
        "Ask the person with a base-move question, a `question` whose `baseMove` names the commit \
         of the base it would bring, and go on as they answer."
            .to_owned(),
        format!(
            "Follow the base only where they answer `{REBASE}` or `{REBASE_AND_BACK}…` for that \
             commit or a later one."
        ),
    ]);
    steps
}

/// Why the move of `follow` cannot be measured, where git cannot measure it, quoting git's reason,
/// or, at Build, the base as git last fetched it lacks what it brings; and the steps that make it
/// measurable: the calls that let what it brings be read before it runs ([`read_first`]), and
/// finding why git cannot measure it, where it cannot.
fn unmeasured(follow: &Follow) -> (String, Vec<String>) {
    let mut steps = read_first(follow);
    let why = match &follow.unseen {
        Some(Unseen::Unmeasured(reason)) => {
            steps.push(FIND_WHY.to_owned());
            format!(
                ", since git cannot measure it: {}",
                reason.trim_end_matches('.')
            )
        }
        Some(Unseen::Unfetched(fetched)) => format!(
            ", since the base as git last fetched it, `{fetched}`, does not hold all that it \
             brings"
        ),
        _ => String::new(),
    };
    (why, steps)
}

/// The calls that let what `follow` brings be read before it runs, where it cannot be: for a pull,
/// a fetch and a rebase in its place; after a fetch of the same call, that fetch in a call of its
/// own; for a revision the guard cannot read, the base or the commit named literally; and for one
/// the base as git last fetched it lacks, a fetch of the base and a rebase onto it as fetched,
/// which a commit only a local branch holds reaches once pushed.
fn read_first(follow: &Follow) -> Vec<String> {
    let mut steps = Vec::new();
    if follow.by == Integration::Pull {
        steps.push(
            "Fetch the base and rebase onto it as fetched, rather than pull: a pull fetches \
             first, so what it brings cannot be read before it runs."
                .to_owned(),
        );
    }
    match &follow.unseen {
        Some(Unseen::Fetched) => steps.push(
            "Fetch the base in a call of its own and rebase or merge in the next: a fetch in the \
             same call moves the base first, so what it brings cannot be read before it runs."
                .to_owned(),
        ),
        Some(Unseen::Unread(word)) => steps.push(format!(
            "Name the base or the commit literally rather than as `{word}`, which the guard \
             cannot read, so that what it brings can be read before it runs."
        )),
        Some(Unseen::Unfetched(fetched)) => steps.push(format!(
            "Fetch the base in a call of its own and rebase or merge onto it as fetched, \
             `{fetched}`, in the next: a move is measured against the base as git last fetched \
             it, which does not hold all that `{}` brings. A commit only a local branch holds \
             reaches it once pushed there.",
            follow.base
        )),
        Some(Unseen::Unmeasured(_)) | None => {}
    }
    steps
}
