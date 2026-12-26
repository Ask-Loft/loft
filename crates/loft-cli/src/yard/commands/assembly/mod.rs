//! `loft yard assembly`: the commands that follow an Assembly along its line. Each acts on the
//! Yard Log of the branch the worktree holding its directory is on, which an Assembly makes its
//! own.

pub mod back;
pub mod brief;
pub mod check;
pub mod hold;
pub mod labels;
pub mod pr;
pub mod run;
pub mod start;

use clap::Subcommand;

use crate::finish::Finished;
use crate::yard::{By, Report, by};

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
    /// records the merge and ships the Assembly; a dropped Assembly takes only its closing.
    Pr(pr::PrArgs),
    /// Check, for a repository's CI, that the tree brings into the base revision no dropped
    /// Assembly the base does not hold: fails, naming each, while it would.
    Check(check::CheckArgs),
    /// Give the brief of the station the Assembly stands at: what it takes from the stations
    /// before it, for the cycle it is in, and nothing else of them. Writes nothing.
    Brief(brief::BriefArgs),
}

impl Action {
    /// The caller the command names, by its host and its session; none where it takes none, as a
    /// repository's CI runs it.
    pub fn caller(&self) -> Option<By<'_>> {
        Some(match self {
            Self::Start(args) => by(&args.writer),
            Self::Back(args) => by(&args.writer),
            Self::Pause(args) => by(&args.writer),
            Self::Resume(args) => by(&args.writer),
            Self::Run(args) => by(&args.writer),
            Self::Pr(args) => by(&args.writer),
            Self::Brief(args) => (&*args.agent.host, args.agent.session.as_ref()),
            Self::Check(_) => return None,
        })
    }

    /// Whether the command reads the time.
    pub fn reads_time(&self) -> bool {
        !matches!(self, Self::Brief(_) | Self::Check(_))
    }

    /// How the command reports an error found before it runs.
    pub fn report(&self) -> Report<'_> {
        match self {
            Self::Start(args) => (start::SCHEMA, &args.output),
            Self::Back(args) => (back::SCHEMA, &args.output),
            Self::Pause(args) => (hold::Deed::Pause.schema(), &args.output),
            Self::Resume(args) => (hold::Deed::Resume.schema(), &args.output),
            Self::Run(args) => (run::SCHEMA, &args.output),
            Self::Pr(args) => (pr::SCHEMA, &args.output),
            Self::Check(args) => (check::SCHEMA, &args.output),
            Self::Brief(args) => (brief::SCHEMA, &args.output),
        }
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
        Action::Check(args) => check::run(root, &args),
        Action::Brief(args) => brief::run(root, args),
    }
}
