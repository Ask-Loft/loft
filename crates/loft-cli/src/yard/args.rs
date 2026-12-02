//! The arguments of `loft yard`: each command, and the options they share. An agent's command
//! names the agent that runs it; a command that acts on a branch's Yard Log names the page
//! server's port, and the write that opens Yard Log may name the base branch it records, or the
//! one it records where git names no branch this one was cut from. A usage error exits 2 and
//! names the argument at fault.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Subcommand};

use crate::out::format::Output;

/// The port the page server listens on unless told another.
pub const DEFAULT_PORT: u16 = 7411;

/// The base branch Yard Log records where the write that opens it names none, git names no
/// branch this one was cut from, and the write names no default.
pub const DEFAULT_BASE: &str = "develop";

#[derive(Subcommand)]
pub enum YardAction {
    /// Answer Claude Code's command hooks for the events a user's mod cannot hear.
    Claude {
        #[command(subcommand)]
        action: super::claude::Action,
    },
    /// Translate native Codex hooks and run their session worker.
    Codex {
        #[command(subcommand)]
        action: super::codex::Action,
    },
    /// Read the branch's Yard Log: all of it, or what changed since a revision.
    Read(ReadArgs),
    /// Write a batch of blocks, read as JSON from `--input`, and send its questions, approvals
    /// and plans with `--send`.
    Write(WriteArgs),
    /// Withdraw an open submission.
    Withdraw(WithdrawArgs),
    /// Change fields of a task as Yard Log holds it, or with `--release` return the calling
    /// agent's active tasks to `open`.
    Task(TaskArgs),
    /// Wait until a submission is answered or withdrawn, or Yard Log is closed, for at most
    /// `--timeout` seconds.
    Wait(WaitArgs),
    /// Close the branch's Yard Log once its work is finished.
    Close(CloseArgs),
    /// On the base branch, once `loft publish` is committed, record the publish in the Yard Log
    /// of the branch the merge brought in.
    Published(PublishedArgs),
    /// Record the person's answers and decisions given in the agent host's own dialog.
    Answer(AnswerArgs),
    /// Record that a session continues one that ended, as after `/clear` or a resume.
    Continue(ContinueArgs),
    /// Report the protocol the `loft yard` commands speak, the yardlog formats they read and
    /// write, and whether the working tree of the directory, or of the session `--session` names,
    /// uses Loft.
    Protocol(ProtocolArgs),
    /// Bring every open Yard Log under the tree's `.yard/` up to this `loft`'s format.
    Upgrade(UpgradeArgs),
    /// Report what the agents working on the branch consulted: the sums of its consultation
    /// files in all, by stage, by session and by agent type.
    Consultation(ConsultationArgs),
    /// Give the address of the branch's Yard Log on the Yard page, with a line on what the page
    /// shows, or say that no page server serves it.
    Page(PageArgs),
    /// Run the page server on the loopback interface and the addresses `--listen` names, unless one
    /// of a newer `loft`, or of this version on those addresses or, with `--join`, on any, already
    /// serves the port; record the session as heard and its tree as served.
    Serve(ServeArgs),
}

#[derive(Args)]
pub struct ConsultationArgs {
    /// A directory of the worktree whose Yard Log to report, in place of the command's own.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct PageArgs {
    /// A directory of the worktree whose Yard Log's address to give, in place of the command's
    /// own.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct ServeArgs {
    /// The agent host; omitted by legacy Claude callers.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The port to serve the page on.
    #[arg(long, value_name = "PORT", default_value_t = DEFAULT_PORT)]
    pub port: u16,
    /// An IP address of the machine to serve the page on as well as the loopback interface,
    /// `0.0.0.0` for every address; given once for each address.
    #[arg(long, value_name = "ADDRESS", value_parser = super::serve::parse_address)]
    pub listen: Vec<super::serve::Address>,
    /// The session whose mod runs the command, recorded as heard.
    #[arg(long, value_name = "ID")]
    pub session: Option<String>,
    /// A directory of a worktree whose Yard Logs the page server is to serve.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    /// Replace the running page server whatever its version and addresses, as one built anew
    /// from the same version on the same addresses would not otherwise.
    #[arg(long)]
    pub replace: bool,
    /// Join a running page server of this version whatever addresses it listens on, rather than
    /// replace one that listens on other addresses than this command would; where this command
    /// starts a page server, it listens on the addresses the last one served on, not on `--listen`.
    #[arg(long, conflicts_with = "replace")]
    pub join: bool,
    #[command(flatten)]
    pub output: Output,
}

/// The arguments of `loft yard protocol`: a host may name the session it asks for, whose working
/// stage may lie in another worktree than the directory's.
#[derive(Args)]
pub struct ProtocolArgs {
    /// The host of the session `--session` names.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The id of the session whose main agent's working tree is reported, in place of the
    /// directory's.
    #[arg(long, value_name = "ID")]
    pub session: Option<String>,
    #[command(flatten)]
    pub output: Output,
}

/// The agent that runs a command, as a host names it.
#[derive(Args, Clone, Default)]
pub struct Runner {
    /// The agent host; omitted by legacy Claude callers.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The id of the session whose agent runs the command.
    #[arg(long, value_name = "ID")]
    pub session: Option<String>,
    /// The id of the subagent that runs the command; the session's main agent where not given.
    #[arg(long, value_name = "ID", requires = "agent_type")]
    pub agent: Option<String>,
    /// The type of the subagent that runs the command.
    #[arg(long, value_name = "TYPE", requires = "agent")]
    pub agent_type: Option<String>,
    /// A directory of the worktree whose Yard Log the command acts on, in place of the agent's
    /// working tree or the command's own directory.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
}

/// The agent that runs a command that changes Yard Log, which must name its session.
#[derive(Args, Clone)]
pub struct Writer {
    /// The agent host; omitted by legacy Claude callers.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The id of the session whose agent runs the command.
    #[arg(long, value_name = "ID", required = true)]
    pub session: String,
    /// The id of the subagent that runs the command; the session's main agent where not given.
    #[arg(long, value_name = "ID", requires = "agent_type")]
    pub agent: Option<String>,
    /// The type of the subagent that runs the command.
    #[arg(long, value_name = "TYPE", requires = "agent")]
    pub agent_type: Option<String>,
    /// A directory of the worktree whose Yard Log the command acts on, in place of the agent's
    /// working tree or the command's own directory.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
}

impl From<Writer> for Runner {
    fn from(writer: Writer) -> Self {
        Self {
            host: writer.host,
            session: Some(writer.session),
            agent: writer.agent,
            agent_type: writer.agent_type,
            tree: writer.tree,
        }
    }
}

/// Where a command finds the page server: its port, named in the result where none runs.
#[derive(Args, Clone)]
pub struct Beyond {
    /// The page server's port, named where no page server runs.
    #[arg(long, value_name = "PORT", default_value_t = DEFAULT_PORT)]
    pub port: u16,
}

#[derive(Args)]
pub struct ReadArgs {
    /// Return only the blocks written, answered or decided after this revision.
    #[arg(long, value_name = "REVISION")]
    pub since: Option<u64>,
    /// Return every version of each block returned, oldest first.
    #[arg(long)]
    pub versions: bool,
    #[command(flatten)]
    pub details: ReadDetails,
    /// Record the revision read as the one the calling agent last read: the agent's own read.
    #[arg(long, requires = "session")]
    pub mark_read: bool,
    /// Add the calling agent's briefing: where Yard Log stands for it, as fields and as text.
    #[arg(long, requires = "session")]
    pub context: bool,
    #[command(flatten)]
    pub agent: Runner,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

/// Optional detailed material accompanying a Yard read.
#[derive(Args)]
pub struct ReadDetails {
    /// Return each `loft` block's report, which is otherwise given by its size in bytes.
    #[arg(long)]
    pub reports: bool,
    /// Include every submission's lifecycle and the caller's explicit read marker.
    #[arg(long)]
    pub submissions: bool,
}

#[derive(Args)]
pub struct WriteArgs {
    /// The file that holds the batch as JSON, or `-` for standard input.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,
    /// Open a submission of the batch's questions, approvals and plans.
    #[arg(long)]
    pub send: bool,
    /// The revision the batch is based on: a block of it changed since is refused.
    #[arg(long, value_name = "REVISION")]
    pub based_on: Option<u64>,
    /// The branch this one is merged into, recorded in Yard Log's root where this write opens it,
    /// whichever branch git says this one was cut from.
    #[arg(long, value_name = "BRANCH")]
    pub base: Option<String>,
    /// The branch recorded in Yard Log's root where this write opens it without `--base` and git
    /// names no local branch this one was cut from; `develop` where this is not given.
    #[arg(long, value_name = "BRANCH")]
    pub default_base: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct WithdrawArgs {
    /// The key of the submission.
    #[arg(long, value_name = "KEY")]
    pub submission: String,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
#[command(group(ArgGroup::new("target").required(true).args(["id", "release"])))]
pub struct TaskArgs {
    /// The id of the task to change.
    #[arg(value_name = "ID")]
    pub id: Option<String>,
    /// Return each active task assigned to the calling agent to `open`, in one write.
    #[arg(long, conflicts_with_all = ["id", "state", "title", "detail", "kind", "mirror"])]
    pub release: bool,
    /// Mirror a native task update: leave a task assigned to another agent, and an unassigned
    /// task of a stage the calling agent does not own, as they are, and keep the state of a
    /// done or dropped task.
    #[arg(long, requires = "id")]
    pub mirror: bool,
    /// The task's new state.
    #[arg(long, value_name = "STATE", value_parser = ["open", "active", "done", "dropped"])]
    pub state: Option<String>,
    /// The task's new title.
    #[arg(long, value_name = "TEXT")]
    pub title: Option<String>,
    /// The task's new detail.
    #[arg(long, value_name = "TEXT")]
    pub detail: Option<String>,
    /// The task's new type.
    #[arg(long = "type", value_name = "TYPE", value_parser = ["regular", "fix"])]
    pub kind: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct WaitArgs {
    /// The key of the submission.
    #[arg(long, value_name = "KEY")]
    pub submission: String,
    /// The most seconds to wait before returning `pending`; more than 540 is taken as 540.
    #[arg(long, value_name = "SECONDS", default_value_t = 540)]
    pub timeout: u64,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct CloseArgs {
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct PublishedArgs {
    /// The branch whose Yard Log the merge brought into the base branch.
    #[arg(long, value_name = "BRANCH")]
    pub branch: String,
    /// A note on the publish, in Markdown.
    #[arg(long, value_name = "TEXT")]
    pub note: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct AnswerArgs {
    /// The file that holds the answers and decisions as JSON, or `-` for standard input.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct UpgradeArgs {
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct ContinueArgs {
    /// The agent host; omitted by legacy Claude callers.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The id of the session that goes on.
    #[arg(long, value_name = "ID")]
    pub session: String,
    /// The id of the session that ended, which `--session` continues.
    #[arg(long, value_name = "ID")]
    pub from: String,
    #[command(flatten)]
    pub output: Output,
}

/// Parses an open adapter identifier before a command can write anything.
fn host(value: &str) -> Result<String, String> {
    yardlog::actor::identity::is_host_id(value)
        .then(|| value.to_owned())
        .ok_or_else(|| "a host starts with a lowercase letter and holds at most 64 lowercase letters, digits or hyphens".to_owned())
}
