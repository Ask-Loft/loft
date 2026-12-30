//! What one version of a block holds, for each of the eight kinds.

use crate::actor::act::Time;
use crate::record::answer::Answer;
use crate::record::datum::Datum;
use crate::record::intent::Intent;
use crate::record::keys::{BlockKey, Key, RunKey, YardLogKey};
use crate::record::line::{GateId, StationId};

macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $word:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($variant),*
        }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),*];

            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $word),*
                }
            }

            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($word => Some(Self::$variant),)*
                    _ => None,
                }
            }

            /// The words this field takes, as a refusal lists them.
            #[must_use]
            pub fn words() -> String {
                [$(concat!("`", $word, "`")),*].join(", ")
            }
        }
    };
}

pub(crate) use words;

words! {
    /// A block's kind.
    Kind {
        Stage = "stage",
        Note = "note",
        Question = "question",
        Approval = "approval",
        Decision = "decision",
        Task = "task",
        Plan = "plan",
        Loft = "loft",
    }
}

words! {
    /// A stage's status.
    Status { Planned = "planned", Active = "active", Done = "done", Dropped = "dropped" }
}

words! {
    /// A task's state.
    TaskState { Open = "open", Active = "active", Done = "done", Dropped = "dropped" }
}

impl TaskState {
    /// Whether the task's work is still to do or under way: `open` or `active`.
    #[must_use]
    pub const fn is_unfinished(self) -> bool {
        matches!(self, Self::Open | Self::Active)
    }
}

words! {
    /// A task's type: the sort of work it is.
    TaskType { Regular = "regular", Fix = "fix", Review = "review" }
}

words! {
    /// A note's tone.
    Tone { Info = "info", Success = "success", Warning = "warning", Danger = "danger" }
}

words! {
    /// The report of `loft`'s that a `loft` block records.
    View {
        SpecChange = "spec-change",
        Decision = "decision",
        Trace = "trace",
        Findings = "findings",
        Publish = "publish",
    }
}

words! {
    /// The person's decision of an approval or a plan.
    Verdict { Approved = "approved", Rejected = "rejected" }
}

impl Kind {
    /// Whether the person answers or decides blocks of this kind.
    #[must_use]
    pub const fn is_asked(self) -> bool {
        matches!(self, Self::Question | Self::Approval | Self::Plan)
    }
}

/// One version of a block: its kind's fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Stage(Stage),
    Note(Note),
    Question(Question),
    Approval(Approval),
    Decision(Decision),
    Task(Task),
    Plan(Plan),
    Loft(Box<Loft>),
}

impl Body {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Stage(_) => Kind::Stage,
            Self::Note(_) => Kind::Note,
            Self::Question(_) => Kind::Question,
            Self::Approval(_) => Kind::Approval,
            Self::Decision(_) => Kind::Decision,
            Self::Task(_) => Kind::Task,
            Self::Plan(_) => Kind::Plan,
            Self::Loft(_) => Kind::Loft,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub title: String,
    pub goal: Option<String>,
    pub status: Status,
    /// An Assembly's stage's station, by the id its line gives it.
    pub station: Option<StationId>,
    /// The check commands the agent declares for a stage of Build or QA, each as the command
    /// line that runs it.
    pub checks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub title: Option<String>,
    pub markdown: String,
    pub tone: Option<Tone>,
    pub folded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub prompt: String,
    pub header: String,
    pub context: Option<String>,
    pub options: Vec<Choice>,
    /// Whether more than one option may be chosen.
    pub multiple: bool,
    /// The `ownWords` flag as the agent wrote it, kept as written; every question takes the
    /// person's own words beside its options whatever it says.
    pub own_words: bool,
    /// The roles responsible for it; none are set up yet, so it goes to the person.
    pub roles: Vec<String>,
    /// What an issue of QA stands on.
    pub issue: Option<Issue>,
    /// The move of the Assembly's base it asks the person about, whose options `loft` gives.
    pub base_move: Option<BaseMove>,
    /// The gap in a sub-assembly's part it raises in the main, whose options `loft` gives.
    pub gap: Option<Gap>,
}

/// A gap a sub-assembly's Build found in its part, raised in its main (the Feature "Raise a spec
/// gap in the main"): the sub-assembly, and each node of its part the gap stands on, with its kind
/// and name as the main's approved spec diff had them when the gap was raised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub sub: GapSub,
    pub nodes: Vec<TouchedNode>,
}

/// The sub-assembly that raised a gap: its number in the split, its name and its branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapSub {
    pub number: u32,
    pub name: String,
    pub branch: String,
}

/// The move of an Assembly's base that a question asks the person about (the Feature "Follow the
/// base"): the commit of the base it names, the move's tip; whether the branch held that commit
/// when the question was sent, as after a rebase; and what of the Assembly the move touched then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseMove {
    pub commit: String,
    pub held: bool,
    pub touched: Touched,
}

/// What of an Assembly a move of its base touches: the files, from the top of the worktree, and
/// the spec nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    pub files: Vec<String>,
    pub nodes: Vec<TouchedNode>,
}

/// A spec node a move of the base touches: its key, its kind and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchedNode {
    pub key: Key,
    pub kind: String,
    pub name: String,
}

/// What an issue of QA stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// A failed run of a declared check.
    Run(RunKey),
    /// A finding of a `findings` view, by the view's block, the finding's rule and the key of
    /// the node it names.
    Finding {
        view: BlockKey,
        rule: String,
        node: Option<Key>,
    },
    /// A review's finding, in the issue's own words.
    Review(String),
}

/// Who took a decision of an Assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakenBy {
    /// The person, as git names them for the repository.
    Person { name: String, email: String },
    /// The agent, with the model its session's events last gave for it.
    Agent {
        agent: crate::Agent,
        model: Option<String>,
    },
}

/// One option of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub detail: Option<String>,
    pub recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub title: String,
    pub markdown: String,
    /// The gate of an Assembly it serves.
    pub gate: Option<GateId>,
    /// What an Assembly's intent holds beside its words.
    pub intent: Intent,
    /// How an Assembly's spec diff answers the intent, in place of Markdown.
    pub answer: Answer,
}

/// A decision's fields; its number belongs to the block, which keeps it through every version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub title: String,
    pub consequence: String,
    /// The question it settles.
    pub question: Option<BlockKey>,
    /// Who took a decision of an Assembly.
    pub taken_by: Option<TakenBy>,
    /// The spec nodes it bears on, by their keys.
    pub bears_on: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub title: String,
    pub detail: Option<String>,
    pub state: TaskState,
    /// Why a dropped task was dropped.
    pub reason: Option<String>,
    /// Its type, written `type`: a fix the person asked for, a review of the change, or regular
    /// work.
    pub kind: TaskType,
    /// Execution assignment, independent of the stage's owner.
    pub assignee: Option<crate::Agent>,
    /// The spec nodes it serves, by their keys.
    pub serves: Vec<Key>,
    /// The issue it closes, a question of QA, once the task is done.
    pub closes: Option<BlockKey>,
    /// The branch's head commit when the task was made done.
    pub commit: Option<String>,
    /// The sub-assembly of a main Assembly's split that works a task of its Build; none where
    /// the task is the main's own work.
    pub sub_assembly: Option<SubAssembly>,
}

/// The sub-assembly of a main Assembly's split that works a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubAssembly {
    /// Its number in the split, from 1.
    pub number: u32,
    /// Where it runs once it has started, which Yard Client records and an agent never gives.
    pub started: Option<SubAssemblyLog>,
}

/// Where a started sub-assembly runs: its Yard Log, by its key, and its branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubAssemblyLog {
    pub key: YardLogKey,
    pub branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub title: String,
    pub markdown: String,
    /// The file the plan came from.
    pub path: Option<String>,
    /// Whether the agent presented it in plan mode.
    pub plan_mode: bool,
    /// Whether the person's approval of the plan takes the spec gate's approval as given for the
    /// `spec-change` views recorded until another plan is approved (the Feature "Guard each
    /// mode").
    pub preapproves_spec_edits: bool,
    /// The gate of an Assembly it serves.
    pub gate: Option<GateId>,
}

/// A report of `loft`'s, as the block recorded it, with what the agent asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loft {
    pub view: View,
    pub note: Option<String>,
    /// The base revision a `spec-change`, `trace` or `findings` view compares with.
    pub base: Option<String>,
    /// The decision a `decision` view records, by its slug, key or label.
    pub decision: Option<String>,
    /// The agent's reasons for the findings a `findings` view leaves in place.
    pub reasons: Vec<Reason>,
    pub recorded: Recorded,
    pub report: Datum,
}

/// Why the agent leaves a finding in place, by its rule and the key of the node it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub rule: String,
    pub key: Key,
    pub reason: String,
}

/// Where and when a report was computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub commit: Option<String>,
    pub branch: Option<String>,
    /// Whether the working tree held changes not committed.
    pub dirty: bool,
    /// The state root of the tree's specification, where a `spec-change` view recorded it.
    pub state_root: Option<String>,
    /// The version of the `loft` that computed it.
    pub loft: String,
    pub at: Time,
}
