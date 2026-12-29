//! `loft yard assembly`: the commands that follow an Assembly along its line. Each acts on the
//! Yard Log of the branch the worktree holding its directory is on, which an Assembly makes its
//! own.

pub mod back;
pub mod brief;
pub mod check;
pub mod hold;
pub mod labels;
mod opening;
pub mod part;
pub mod pr;
pub mod run;
pub mod ship;
pub mod shipped;
pub mod size;
pub mod start;
mod sub_assembly;

use clap::Subcommand;

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::{By, by};

/// An `assembly` command and its arguments.
#[derive(Subcommand)]
pub enum Action {
    /// Start an Assembly on the branch the worktree is on, which has no Yard Log yet: open its
    /// Yard Log on the line `greenfield`, at Intent.
    Start(start::StartArgs),
    /// Send the Assembly back to a station before its own, as the person asked in the chat, with
    /// their reason: recorded for the person, by git's `user.name` and `user.email`.
    Back(back::BackArgs),
    /// Pause the Assembly where it stands, as the person asked in the chat, with their reason
    /// where they gave one: recorded for the person, by git's `user.name` and `user.email`.
    Pause(hold::PauseArgs),
    /// Resume the Assembly the person paused, as they asked in the chat: recorded for them.
    Resume(hold::ResumeArgs),
    /// Record a run of a check declared in the agent's working stage, as an adapter sees its
    /// shell command: its start before the command runs, its end with the exit code after it.
    Run(run::RunArgs),
    /// Record the pull request of the Assembly's ship request as the forge gives it: a merged one
    /// records the merge and ships the Assembly, and a sub-assembly's tells its main; a dropped
    /// Assembly takes only its closing. With `--task`, a main Assembly's agent records the merge
    /// of the sub-assembly its task names.
    Pr(pr::PrArgs),
    /// Ship a main Assembly on its sub-assemblies' merges, with no pull request of its own, once
    /// the person approves its ship request: its branch holds no commit its base lacks, and each
    /// sub-assembly is shipped or dropped.
    Ship(ship::ShipArgs),
    /// Check, for a repository's CI, that the tree brings into the base revision no dropped
    /// Assembly the base does not hold: fails, naming each, while it would.
    Check(check::CheckArgs),
    /// Give the brief of the station the Assembly stands at: what it takes from the stations
    /// before it, for the cycle it is in, and nothing else of them. Writes nothing.
    Brief(brief::BriefArgs),
    /// Give the size of a piece of work, S, M, L or XL, from the Features, Requirements, criteria,
    /// parts of the code and tasks it reaches: from what the repository's shipped Assemblies of a
    /// like reach took, where at least three are known, else from the reach. Writes nothing.
    Size(size::SizeArgs),
    /// Write a sub-assembly's part of its main Assembly's approved spec diff onto its tree at
    /// Specify: each node of the part as the main's approved spec diff has it, every other node
    /// as the base holds it. Writes nothing to Yard Log.
    Part(part::take::PartArgs),
}

impl Action {
    /// The caller the command names, its schema and its output; none where it takes no caller, as a
    /// repository's CI runs it.
    pub fn caller(&self) -> Option<(By<'_>, &'static str, &Output)> {
        Some(match self {
            Self::Start(args) => (by(&args.writer), start::SCHEMA, &args.output),
            Self::Back(args) => (by(&args.writer), back::SCHEMA, &args.output),
            Self::Pause(args) => (by(&args.writer), hold::Deed::Pause.schema(), &args.output),
            Self::Resume(args) => (by(&args.writer), hold::Deed::Resume.schema(), &args.output),
            Self::Run(args) => (by(&args.writer), run::SCHEMA, &args.output),
            Self::Pr(args) => (by(&args.writer), pr::SCHEMA, &args.output),
            Self::Ship(args) => (by(&args.writer), ship::SCHEMA, &args.output),
            Self::Brief(args) => {
                let agent = (&*args.agent.host, args.agent.session.as_ref());
                (agent, brief::SCHEMA, &args.output)
            }
            Self::Size(args) => {
                let agent = (&*args.agent.host, args.agent.session.as_ref());
                (agent, size::SCHEMA, &args.output)
            }
            Self::Part(args) => {
                let agent = (&*args.agent.host, args.agent.session.as_ref());
                (agent, part::take::SCHEMA, &args.output)
            }
            Self::Check(_) => return None,
        })
    }
}

/// Runs an `assembly` command in `root`.
pub fn run(root: &std::path::Path, action: Action) -> Finished {
    match action {
        Action::Start(args) => start::run(root, args),
        Action::Back(args) => back::run(root, args),
        Action::Pause(args) => hold::pause(root, args),
        Action::Resume(args) => hold::resume(root, args),
        Action::Run(args) => run::run(root, args),
        Action::Pr(args) => pr::run(root, args),
        Action::Ship(args) => ship::run(root, args),
        Action::Check(args) => check::run(root, &args),
        Action::Brief(args) => brief::run(root, args),
        Action::Size(args) => size::run(root, &args),
        Action::Part(args) => part::take::run(root, args),
    }
}
