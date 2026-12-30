//! The arguments of `loft yard`: each command, and the options they share. An agent's command
//! names the agent that runs it; a command that acts on a branch's Yard Log may name the branch
//! its worktree is to be on, and names the page server's port; and the write that opens Yard Log
//! may name the base branch it records, or the one it records where git names no branch this one
//! was cut from. A usage error exits 2 and names the argument at fault.

use std::path::PathBuf;

use clap::builder::PossibleValuesParser;
use clap::{ArgGroup, Args};
use yardlog::record::body::{TaskState, TaskType};

use crate::out::format::Output;

/// The port the page server listens on unless told another.
pub const DEFAULT_PORT: u16 = 7411;

/// The base branch Yard Log records where the write that opens it names none, git names no
/// branch this one was cut from, and the write names no default.
pub const DEFAULT_BASE: &str = "develop";

#[derive(Args)]
pub struct ConsultationArgs {
    /// A directory of the worktree whose Yard Log to report, in place of the command's own.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    /// The branch the worktree the command acts on is to be on: on another, or on a detached HEAD,
    /// the command is refused.
    #[arg(long, value_name = "BRANCH")]
    pub branch: Option<String>,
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
    pub beyond: OnBranch,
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

impl From<&yardlog::Agent> for Runner {
    fn from(agent: &yardlog::Agent) -> Self {
        let sub = agent.subagent.as_ref();
        Self {
            host: agent.host.clone(),
            session: Some(agent.session.clone()),
            agent: sub.map(|sub| sub.id.clone()),
            agent_type: sub.map(|sub| sub.kind.clone()),
            tree: None,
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

/// What a command that acts on a branch's Yard Log takes beside its agent: the branch it means,
/// and where it finds the page server.
#[derive(Args, Clone)]
pub struct OnBranch {
    /// The branch the worktree the command acts on is to be on: on another, or on a detached HEAD,
    /// the command is refused and changes nothing.
    #[arg(long, value_name = "BRANCH")]
    pub branch: Option<String>,
    #[command(flatten)]
    pub page: Beyond,
}

impl From<Beyond> for OnBranch {
    /// Of a caller that means whichever branch the worktree is on.
    fn from(page: Beyond) -> Self {
        Self { branch: None, page }
    }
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
    pub beyond: OnBranch,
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
    /// Mirror the agent's own task list: a task of an Assembly may then leave out the spec nodes
    /// it serves and, where it is dropped, its reason, neither of which that list holds.
    #[arg(long)]
    pub mirror: bool,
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
    /// The parent of the wave whose Yard Log this write opens or finds open, as
    /// `<branch>:<stage id>`: the stage, of that branch's Yard Log, that opened the wave. The
    /// branch becomes the base branch of a Yard Log this write opens; an open one takes the parent
    /// once, and only where its base branch is that branch.
    #[arg(long, value_name = "BRANCH:STAGE", value_parser = parent, conflicts_with = "base")]
    pub parent: Option<ParentArg>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: OnBranch,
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
    pub beyond: OnBranch,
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
    #[arg(long,
          conflicts_with_all = ["id", "state", "reason", "title", "detail", "kind", "mirror"])]
    pub release: bool,
    /// Mirror a native task update: leave a task assigned to another agent, and an unassigned
    /// task of a stage the calling agent does not own, as they are, and keep the state of a
    /// done or dropped task. A task that names the spec nodes it serves is not dropped by it.
    #[arg(long, requires = "id")]
    pub mirror: bool,
    /// The task's new state.
    #[arg(long, value_name = "STATE", value_parser = PossibleValuesParser::new(TaskState::ALL.iter().map(|state| state.as_str())))]
    pub state: Option<String>,
    /// Why the task is dropped; a task of an Assembly is not dropped without it.
    #[arg(long, value_name = "TEXT")]
    pub reason: Option<String>,
    /// The task's new title.
    #[arg(long, value_name = "TEXT")]
    pub title: Option<String>,
    /// The task's new detail.
    #[arg(long, value_name = "TEXT")]
    pub detail: Option<String>,
    /// The task's new type.
    #[arg(long = "type", value_name = "TYPE", value_parser = PossibleValuesParser::new(TaskType::ALL.iter().map(|kind| kind.as_str())))]
    pub kind: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: OnBranch,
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
    /// Record the session as heard where the wait ends `pending`, for a host whose adapter sends
    /// no heartbeat of its own, so that no other session takes the submission up for 60 seconds.
    #[arg(long)]
    pub heartbeat: bool,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: OnBranch,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct CloseArgs {
    /// Drop the branch's Assembly for the person's reason, given in their words: final, and kept
    /// from the base branch where `.yard/` is committed.
    #[arg(long, value_name = "REASON", num_args = 0..=1, default_missing_value = "")]
    pub drop: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: OnBranch,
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
    pub beyond: OnBranch,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct FlushArgs {
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct BackfillArgs {
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct StatusArgs {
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
pub struct UsageArgs {
    /// The file that holds the outside run and its requests as JSON, or `-` for standard input.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,
    /// A directory of the worktree whose Yard Log holds the run's task, in place of the
    /// command's own directory.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    #[command(flatten)]
    pub beyond: OnBranch,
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

/// A wave's parent as `--parent` names it: the parent's branch and the id of its stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentArg {
    pub branch: String,
    pub stage: yardlog::Handle,
}

/// Reads `<branch>:<stage id>`; git allows no `:` in a branch's name.
fn parent(value: &str) -> Result<ParentArg, String> {
    let (branch, stage) = value
        .split_once(':')
        .filter(|(branch, _)| !branch.is_empty())
        .ok_or_else(|| "a parent is `<branch>:<stage id>`".to_owned())?;
    let stage = yardlog::Handle::parse(stage).map_err(|error| error.to_string())?;
    Ok(ParentArg {
        branch: branch.to_owned(),
        stage,
    })
}

/// Parses an open adapter identifier before a command can write anything.
pub(super) fn host(value: &str) -> Result<String, String> {
    yardlog::actor::identity::SessionKey::names_host(value)
        .then(|| value.to_owned())
        .ok_or_else(|| "a host starts with a lowercase letter and holds at most 64 lowercase letters, digits or hyphens".to_owned())
}
