//! Yard Log as records: a root, and for each stage the stage and its blocks. Nothing is
//! overwritten: a block keeps every version, a submission every change of its state, and an
//! answer or outcome stays as it was given.
//! The records are ordered by their Act's time, and by key between two of one time; what follows
//! from them is in `query` and `stages`.

use crate::actor::act::{Act, Actor, Agent, Channel, Time};
use crate::actor::lineage::Lineage;
use crate::record::assembly::Assembly;
use crate::record::body::{Body, Kind, Verdict};
use crate::record::format::Format;
use crate::record::keys::{
    BlockKey, CommentKey, CycleKey, Handle, Key, ResponseKey, RunKey, StageKey, SubmissionKey,
    VersionKey, YardLogKey,
};
use crate::record::line::StationId;

/// One branch's Yard Log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YardLog {
    pub root: Root,
    /// Each stage's file, in the order of [`Root::stages`].
    pub stages: Vec<StageFile>,
    /// The machine's chains of continuations, by which every comparison of agents counts a
    /// session as the first of its chain, and its T3 delegates' launchers. It is the machine's, not the branch's: no file of
    /// Yard Log holds it, and a log read without one compares sessions as they are.
    pub lineage: Lineage,
}

/// What `yardlog.yaml` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub format: Format,
    pub key: YardLogKey,
    pub branch: String,
    /// The branch this one is merged into, recorded when Yard Log was opened: its tip decides
    /// whether a merge closed Yard Log.
    pub base: String,
    /// The branch's name when Yard Log was opened, where the branch has been renamed since.
    pub opened_as: Option<String>,
    /// Where Yard Log is a wave's or a sub-assembly's: the parent's Yard Log, the parent's stage
    /// that opened it and, for a sub-assembly, the main's task for it.
    pub parent: Option<Parent>,
    pub title: String,
    pub revision: u64,
    /// The Act of the write that opened it.
    pub opened: Act,
    /// The stages in order, each by its key with its id.
    pub stages: Vec<StageEntry>,
    pub submissions: Vec<Submission>,
    /// The keys of Yard Logs of the same branch, opened apart, that were merged into this one.
    pub merged: Vec<YardLogKey>,
    pub closed: Option<Act>,
    /// The Act of each change this copy holds, in the order it came to hold them: two copies
    /// that each changed Yard Log since their base always differ here, so git never takes
    /// either root whole.
    pub acts: Vec<Act>,
    /// The revision this copy had before a merge that is not settled yet.
    pub unsettled_since: Option<u64>,
    /// The Acts of the changes a merge brought in that this copy did not hold, until settled.
    pub arriving: Vec<Act>,
    pub settlings: Vec<Settling>,
    /// What an Assembly's root holds beside a plain root's; none for a plain Yard Log.
    pub assembly: Option<Box<Assembly>>,
}

/// The parent of a wave's Yard Log (the Feature "Nest a branch under a stage"): the parent's Yard
/// Log, on the wave's base branch, and the parent's stage that opened the wave. A sub-assembly's
/// (the Feature "Start a sub-assembly") is its main Assembly's Yard Log, the main's stage that
/// holds its task for the sub-assembly, and that task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent {
    pub key: YardLogKey,
    pub opened_by: StageKey,
    /// The main's task for a sub-assembly; none for a wave.
    pub task: Option<BlockKey>,
}

/// The main Assembly a sub-assembly's root names (the Feature "Start a sub-assembly"): the main's
/// Yard Log and the main's task for the sub-assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainRef {
    pub key: YardLogKey,
    pub task: BlockKey,
}

/// A stage as the root lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageEntry {
    pub key: StageKey,
    pub id: Handle,
}

/// One stage's file: the stage and its blocks in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageFile {
    pub stage: Block,
    pub blocks: Vec<Block>,
    /// The runs of the stage's declared checks, in the order they started.
    pub runs: Vec<Run>,
}

/// One run of a check declared for an Assembly's stage, measured by the adapter from the shell
/// command it saw: none of the command's output is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub key: RunKey,
    /// The check's command line, as declared.
    pub check: String,
    /// The Act that recorded its start, by the agent that ran it.
    pub act: Act,
    pub end: Option<RunEnd>,
    /// What the run found, in Markdown, as the agent summed it up.
    pub summary: Option<String>,
}

/// The end of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunEnd {
    pub at: Time,
    pub exit: i64,
}

/// A block of any kind, a stage included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub key: BlockKey,
    pub id: Handle,
    pub kind: Kind,
    /// A decision's number.
    pub number: Option<u32>,
    /// Every version, in the order written.
    pub versions: Vec<Version>,
    /// The person's answers to a question, or outcomes of an approval or a plan.
    pub responses: Vec<Response>,
    /// The person's comments on it while it waited on them, never rewritten.
    pub comments: Vec<Comment>,
}

/// The person's words on a block that waits on them, without a verdict: it leaves the block
/// waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub key: CommentKey,
    pub act: Act,
    pub channel: Channel,
    pub arrived: Option<Arrival>,
    pub text: String,
}

/// One version of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub key: VersionKey,
    pub act: Act,
    pub arrived: Option<Arrival>,
    pub body: Body,
    /// For a version of a task of an Assembly, the cycle under way when it was written, which
    /// `loft` records and the agent never gives; none for any other version, or one written before
    /// `yardlog/4`.
    pub cycle: Option<CycleKey>,
    /// For a version that `loft` wrote as another of its task stood, so that the task goes on into
    /// a cycle of Build, that other version: this one stands next after it, whatever their times.
    pub repeats: Option<VersionKey>,
}

/// When a record that a merge brought into this copy arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// Brought by a merge that is not settled yet.
    Pending,
    /// At the revision of the settling.
    At(u64),
}

/// An answer to a question, or the outcome of an approval or a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub key: ResponseKey,
    pub act: Act,
    pub channel: Channel,
    pub arrived: Option<Arrival>,
    pub given: Given,
}

/// What the person gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    Answer {
        /// The labels chosen, in the question's order.
        chosen: Vec<String>,
        /// The person's own words, in place of or beside the labels.
        words: Option<String>,
        notes: Option<String>,
    },
    Outcome {
        verdict: Verdict,
        reason: Option<String>,
        /// Where a rejection of an Assembly's block sends it: its block's station, or an
        /// earlier one.
        station: Option<StationId>,
    },
}

/// What an agent put to the person at once, and waits on once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    pub key: SubmissionKey,
    /// Its `question`, `approval` and `plan` blocks, in the batch's order.
    pub blocks: Vec<BlockKey>,
    /// Every change of its state, the send first.
    pub changes: Vec<Change>,
}

/// One change of a submission's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub what: Happened,
    pub act: Act,
    pub arrived: Option<Arrival>,
}

/// What happened to a submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Happened {
    Sent,
    /// Another session's main agent took it up, its sender having stopped.
    TakenUp,
    Answered,
    Withdrawn,
}

impl Happened {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::TakenUp => "taken-up",
            Self::Answered => "answered",
            Self::Withdrawn => "withdrawn",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Sent, Self::TakenUp, Self::Answered, Self::Withdrawn]
            .into_iter()
            .find(|what| what.as_str() == text)
    }
}

/// What settling Yard Log after a merge changed, as one Act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settling {
    pub act: Act,
    /// Each block given another id, with the old id and the new.
    pub renamed: Vec<(BlockKey, Handle, Handle)>,
    /// Each decision given another number, with the old number and the new.
    pub renumbered: Vec<(BlockKey, u32, u32)>,
}

impl YardLog {
    /// Yard Log as an agent's first write on `branch` opens it, before the write: revision 0,
    /// with the Act of the write that opens it.
    #[must_use]
    pub fn open(branch: &str, base: &str, at: Time, agent: Agent) -> Self {
        Self {
            root: Root {
                format: Format::CURRENT,
                key: YardLogKey::mint(),
                branch: branch.to_owned(),
                base: base.to_owned(),
                opened_as: None,
                parent: None,
                title: branch.to_owned(),
                revision: 0,
                opened: Act {
                    at,
                    revision: 1,
                    actor: Actor::Agent(agent),
                },
                stages: Vec::new(),
                submissions: Vec::new(),
                merged: Vec::new(),
                closed: None,
                acts: Vec::new(),
                unsettled_since: None,
                arriving: Vec::new(),
                settlings: Vec::new(),
                assembly: None,
            },
            stages: Vec::new(),
            lineage: Lineage::default(),
        }
    }

    /// Every block, each stage before its blocks, in order.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.stages
            .iter()
            .flat_map(|file| std::iter::once(&file.stage).chain(&file.blocks))
    }

    /// Every version of every block, each stage's before its blocks', in order, with the key of
    /// the stage that holds it.
    pub fn versions(&self) -> impl Iterator<Item = (StageKey, &Block, &Version)> {
        self.stages.iter().flat_map(|file| {
            let stage = file.stage.key.stage();
            std::iter::once(&file.stage)
                .chain(&file.blocks)
                .flat_map(move |block| {
                    block
                        .versions
                        .iter()
                        .map(move |version| (stage, block, version))
                })
        })
    }

    /// The block whose key is `key`, with the stage that holds it.
    #[must_use]
    pub fn block(&self, key: BlockKey) -> Option<(&StageFile, &Block)> {
        self.stages.iter().find_map(|file| {
            std::iter::once(&file.stage)
                .chain(&file.blocks)
                .find(|block| block.key == key)
                .map(|block| (file, block))
        })
    }

    /// The block whose id is `id`.
    #[must_use]
    pub fn find(&self, id: &Handle) -> Option<&Block> {
        self.blocks().find(|block| &block.id == id)
    }

    #[must_use]
    pub fn submission(&self, key: SubmissionKey) -> Option<&Submission> {
        self.root.submissions.iter().find(|s| s.key == key)
    }

    /// Whether Yard Log takes no more writes or answers.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.root.closed.is_some()
    }

    /// The Assembly's section, where Yard Log is an Assembly's.
    #[must_use]
    pub fn assembly(&self) -> Option<&Assembly> {
        self.root.assembly.as_deref()
    }

    /// The main Assembly Yard Log names, where it is a sub-assembly's (the Feature "Start a
    /// sub-assembly"): an Assembly's whose parent names the main's task for it.
    #[must_use]
    pub fn main_ref(&self) -> Option<MainRef> {
        self.assembly()?;
        let parent = self.root.parent?;
        Some(MainRef {
            key: parent.key,
            task: parent.task?,
        })
    }

    /// Whether Yard Log is a sub-assembly's: one that names its main Assembly
    /// ([`YardLog::main_ref`]).
    #[must_use]
    pub fn is_sub_assembly(&self) -> bool {
        self.main_ref().is_some()
    }

    /// The station of the stage that holds the block whose key is `key`, where Yard Log is an
    /// Assembly's.
    #[must_use]
    pub fn station_of(&self, key: BlockKey) -> Option<&StationId> {
        let (file, _) = self.block(key)?;
        match &file.stage.current().body {
            Body::Stage(stage) => stage.station.as_ref(),
            _ => None,
        }
    }
}

/// The revision at which a record reached this copy: where a merge brought it, the revision of
/// the settling, and otherwise the revision of its Act.
#[must_use]
pub fn reached(act: &Act, arrived: Option<Arrival>) -> u64 {
    match arrived {
        Some(Arrival::At(revision)) => revision,
        _ => act.revision,
    }
}

pub(crate) fn order(act: &Act, key: Key) -> (Time, Key) {
    (act.at, key)
}

impl Block {
    /// The versions in the order of their Acts, each that repeats another next after that one.
    #[must_use]
    pub fn ordered(&self) -> Vec<&Version> {
        let mut versions: Vec<&Version> = self.versions.iter().collect();
        versions.sort_by_cached_key(|version| self.place(version));
        versions
    }

    /// The latest version, the last of [`Self::ordered`].
    #[must_use]
    pub fn current(&self) -> &Version {
        self.versions
            .iter()
            .max_by_key(|version| self.place(version))
            .expect("a block holds at least one version")
    }

    /// Where `version` stands among the block's versions: by its Act, below the places of the
    /// versions it repeats. A repeat so follows the version it repeats and comes before any change
    /// made after that one, such as another copy's, though the repeat was written later.
    fn place(&self, version: &Version) -> Vec<(Time, Key)> {
        let repeated = |version: &&Version| {
            let key = version.repeats?;
            self.versions.iter().find(|other| other.key == key)
        };
        // Bounded, since files changed by hand can hold versions that repeat each other.
        let mut place: Vec<(Time, Key)> = std::iter::successors(Some(version), repeated)
            .take(self.versions.len())
            .map(|version| order(&version.act, version.key.key()))
            .collect();
        place.reverse();
        place
    }

    /// The version number of `version`: its place among the block's versions, from 1.
    #[must_use]
    pub fn number_of(&self, version: &Version) -> usize {
        self.ordered()
            .iter()
            .position(|other| other.key == version.key)
            .map_or(0, |at| at + 1)
    }

    /// The responses in the order of their Acts.
    #[must_use]
    pub fn ordered_responses(&self) -> Vec<&Response> {
        let mut responses: Vec<&Response> = self.responses.iter().collect();
        responses.sort_by_key(|response| order(&response.act, response.key.key()));
        responses
    }

    /// The comments in the order of their Acts.
    #[must_use]
    pub fn ordered_comments(&self) -> Vec<&Comment> {
        let mut comments: Vec<&Comment> = self.comments.iter().collect();
        comments.sort_by_key(|comment| order(&comment.act, comment.key.key()));
        comments
    }

    /// The latest revision at which a version, answer, outcome or comment of this block reached
    /// this copy.
    #[must_use]
    pub fn reached(&self) -> u64 {
        let versions = self.versions.iter().map(|v| reached(&v.act, v.arrived));
        let responses = self.responses.iter().map(|r| reached(&r.act, r.arrived));
        let comments = self.comments.iter().map(|c| reached(&c.act, c.arrived));
        versions.chain(responses).chain(comments).max().unwrap_or(0)
    }

    /// Writes `body` as the block's new version, made with `act` in the cycle `cycle`.
    pub(crate) fn push_version(&mut self, body: Body, act: &Act, cycle: Option<CycleKey>) {
        self.versions.push(Version {
            key: VersionKey::mint(),
            act: act.clone(),
            arrived: None,
            body,
            cycle,
            repeats: None,
        });
    }
}

impl Submission {
    /// The latest revision at which a change of it reached this copy.
    #[must_use]
    pub fn reached(&self) -> u64 {
        self.changes
            .iter()
            .map(|change| reached(&change.act, change.arrived))
            .max()
            .unwrap_or(0)
    }
}
