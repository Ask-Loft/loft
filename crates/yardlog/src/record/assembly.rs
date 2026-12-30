//! The `assembly` section of an Assembly's root: what its blocks cannot say. Its name and line,
//! the cycles it went through, its pauses and returns, the pins of its spec diff, its pull
//! requests, the moves of its base, the merge bases its writes found with that base, and its
//! drop, its merge or, for a main Assembly, its ship on its sub-assemblies' merges. Each record is
//! kept by its key, or whole, with the Act that made it, so two copies join as the rest of Yard
//! Log does; everything else of an Assembly is read from its blocks.

use crate::actor::act::{Act, Agent, Channel, Time};
use crate::record::body::words;
use crate::record::keys::{
    BlockKey, CycleKey, PauseKey, PullKey, ResponseKey, ReturnKey, StageKey, YardLogKey,
};
use crate::record::line::{GateId, Line, StationId};

/// The `assembly` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembly {
    pub name: String,
    pub line: Line,
    /// Each visit to a station, in the order of its Act.
    pub cycles: Vec<Cycle>,
    pub pauses: Vec<Pause>,
    pub returns: Vec<Return>,
    /// Each spec diff the person approved, pinned when the gate spec approved passed.
    pub pins: Vec<Pin>,
    /// Each record of the pull request of the ship request, the latest last.
    pub pulls: Vec<PullRequest>,
    /// Each move of its base it records, in the order of its Act.
    pub moves: Vec<Move>,
    /// Each merge base of the branch with its base, as git last fetched the base, that a write
    /// found other than the one kept before it, in the order of its Act: the last is the one kept.
    pub merge_bases: Vec<MergeBase>,
    pub dropped: Option<Dropped>,
    pub merged: Option<Merged>,
    /// A main Assembly's ship on its sub-assemblies' merges, with no pull request of its own.
    pub shipped: Option<SplitShipped>,
}

/// What the person did, as Yard Log records it: the Act, where it was made, and the agent that
/// recorded it for the person where the person asked in the chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deed {
    pub act: Act,
    pub channel: Option<Channel>,
    pub recorder: Option<Agent>,
}

/// One visit to a station.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    pub key: CycleKey,
    pub station: StationId,
    /// The Act that started it.
    pub act: Act,
    /// The branch's head commit at its start.
    pub head: Option<String>,
    pub end: Option<CycleEnd>,
}

/// Where `cycle` stands among the Assembly's cycles: by when it started, then by the revision that
/// started it and its key.
fn started(cycle: &Cycle) -> (Time, u64, CycleKey) {
    (cycle.act.at, cycle.act.revision, cycle.key)
}

/// How and when a cycle ended, with the commits made in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleEnd {
    pub act: Act,
    pub how: Ending,
    /// The branch's head commit at its end.
    pub head: Option<String>,
    /// The commits the head reached at the end and did not reach at the start, kept so that a
    /// rebase or a squash merge does not lose them.
    pub commits: Vec<Commit>,
}

/// How a cycle ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// Its station's gate passed, by the approval named.
    Gate {
        gate: GateId,
        approval: ResponseKey,
    },
    /// The agent made active a stage of the next station, which no gate holds back.
    Stage(StageKey),
    /// The person sent the Assembly back.
    Returned(ReturnKey),
    Dropped,
    Merged,
    /// A sub-assembly's cycle at Order or Specify, ended as accepted in its main: the person's
    /// approval of the main's intent passed its gate intent agreed as its start found it, or of
    /// the main's spec diff passed its gate spec approved once its view held its part, and
    /// nothing was put to them.
    Accepted(Box<Accepted>),
}

impl Ending {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Gate { .. } => "gate",
            Self::Stage(_) => "stage",
            Self::Returned(_) => "returned",
            Self::Dropped => "dropped",
            Self::Merged => "merged",
            Self::Accepted(_) => "accepted",
        }
    }
}

/// The person's approval of a main Assembly's intent or spec diff, which a sub-assembly's gate
/// intent agreed or spec approved passes by (the Features "Start a sub-assembly" and "Accept a
/// sub-assembly's part in its main"): the main's Yard Log, its block that serves the gate, and
/// the approval that passed it there, with its Act, which names the person, and where it was
/// given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    pub main: YardLogKey,
    pub block: BlockKey,
    pub approval: ResponseKey,
    /// The Act of the approval, by the person, at the main's revision.
    pub act: Act,
    pub channel: Channel,
}

/// A commit made in a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub subject: String,
    /// The author, as git names them.
    pub author: String,
    pub at: Time,
    pub files: Vec<FileChange>,
}

/// The lines a commit added to and removed from one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub added: u64,
    pub removed: u64,
}

/// A pause of an Assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pause {
    pub key: PauseKey,
    /// What paused it.
    pub by: PausedBy,
    pub deed: Deed,
    /// When an interruption started: when the last of the Assembly's agents was last heard.
    pub since: Option<Time>,
    /// The person's reason, or the reason of the main's return that paused a sub-assembly.
    pub reason: Option<String>,
    /// The branch's head commit at the pause.
    pub head: Option<String>,
    pub resumed: Option<Resume>,
}

words! {
    /// What paused an Assembly: the person, an interruption, or, for a sub-assembly, its main
    /// Assembly sent back to Intent or Specify.
    Cause { Person = "person", Interruption = "interruption", Main = "main" }
}

/// What paused an Assembly, with, for a sub-assembly paused by its main Assembly sent back to
/// Order or Specify, the main's return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PausedBy {
    Person,
    Interruption,
    Main(MainReturn),
}

/// What paused an Assembly, in a word: its `cause`.
impl From<PausedBy> for Cause {
    fn from(by: PausedBy) -> Self {
        match by {
            PausedBy::Person => Self::Person,
            PausedBy::Interruption => Self::Interruption,
            PausedBy::Main(_) => Self::Main,
        }
    }
}

/// The return of a main Assembly that paused one of its sub-assemblies (the Feature "Accept a
/// sub-assembly's part in its main"): the main's Yard Log and the return, whose reason the pause
/// keeps as its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainReturn {
    pub main: YardLogKey,
    pub back: ReturnKey,
}

/// How a pause was lifted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    pub deed: Deed,
    /// The model of the agent that resumed it or recorded the resume, where its session gave one.
    pub model: Option<String>,
}

/// The person sending an Assembly back to an earlier station.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Return {
    pub key: ReturnKey,
    pub deed: Deed,
    pub from: StationId,
    pub to: StationId,
    pub reason: String,
    /// The rejections that went with it, where it came with any, in the order the person gave
    /// them: those naming an earlier station, which sent it back, and those naming the station it
    /// left, whose cycle it ended.
    pub rejections: Vec<ResponseKey>,
    /// The issues whose answers sent it back, where it came with them, in the order the person
    /// answered them.
    pub issues: Vec<BlockKey>,
    /// The gaps of the main's sub-assemblies whose answers sent it back, where it came with them,
    /// in the order the person answered them.
    pub gaps: Vec<BlockKey>,
}

/// The spec diff the person approved, pinned by the state root of its view (the decision "An
/// approved spec diff's commit is found by its state root"): `spec/` is committed only once the
/// person approves, and a rebase may rewrite that commit, so the commit that holds the approved
/// state is found by its state root wherever it lands, and never recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub act: Act,
    /// The `loft` block of the `spec-change` view.
    pub view: BlockKey,
    pub state_root: String,
}

/// One record of the pull request of a ship request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub key: PullKey,
    pub act: Act,
    /// The ship request it serves.
    pub request: BlockKey,
    pub url: String,
    pub number: u64,
    /// Its state, as the forge gave it.
    pub state: String,
    /// The commit pushed.
    pub commit: Option<String>,
}

/// The drop of an Assembly, which is final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub act: Act,
    pub reason: String,
    /// The branch's head commit at the drop.
    pub head: Option<String>,
}

/// The merge of an Assembly's pull request, as the agent learned it from the forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub act: Act,
    pub commit: String,
    /// When the forge merged it.
    pub at: Option<Time>,
    /// The station the Assembly was at when the merge was recorded, which a person's return may
    /// have left before Ship; none in a merge `loft` recorded before `yardlog/5`.
    pub station: Option<StationId>,
}

/// A move of an Assembly's base that its Yard Log records (the Feature "Ship a split feature"): a
/// sub-assembly of the main Assembly merged into the base, by its merge commit, written with the
/// `kind` `merged`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub act: Act,
    pub sub: NamedSub,
    pub commit: String,
}

/// A merge base of the branch with its base, as git last fetched the base, that a write of the
/// Assembly's Yard Log found (the Feature "Follow the base"): the Act of that write and the commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeBase {
    pub act: Act,
    pub commit: String,
}

/// A sub-assembly of a main Assembly as the main's records name it: its number in the split, from
/// 1, its name, and its Yard Log, once it has started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSub {
    pub number: u32,
    pub name: String,
    pub key: Option<YardLogKey>,
}

/// A main Assembly shipped on its sub-assemblies' merges, with no pull request of its own (the
/// Feature "Ship a split feature"): the Act that shipped it, at whose time its days end, and how
/// each sub-assembly of its split ended, in the order of the split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitShipped {
    pub act: Act,
    pub subs: Vec<SubEnded>,
}

/// How a sub-assembly of a main Assembly shipped on their merges ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubEnded {
    pub sub: NamedSub,
    pub how: SubEnding,
}

/// A sub-assembly's end, written `ended`: `merged` into the base, by its merge commit, or
/// `dropped`, with the reason the main's task for it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubEnding {
    Merged { commit: String },
    Dropped { reason: Option<String> },
}

impl Assembly {
    /// A new section on `line`, with no records yet.
    #[must_use]
    pub const fn new(name: String, line: Line) -> Self {
        Self {
            name,
            line,
            cycles: Vec::new(),
            pauses: Vec::new(),
            returns: Vec::new(),
            pins: Vec::new(),
            pulls: Vec::new(),
            moves: Vec::new(),
            merge_bases: Vec::new(),
            dropped: None,
            merged: None,
            shipped: None,
        }
    }

    /// Whether its merge is recorded: its pull request's, or, for a main Assembly shipped on its
    /// sub-assemblies' merges, theirs.
    #[must_use]
    pub const fn merge_recorded(&self) -> bool {
        self.merged.is_some() || self.shipped.is_some()
    }

    /// The current cycle: the one whose Act is latest.
    #[must_use]
    pub fn current(&self) -> Option<&Cycle> {
        self.cycles.iter().max_by_key(|cycle| started(cycle))
    }

    /// The current cycle, to change.
    pub fn current_mut(&mut self) -> Option<&mut Cycle> {
        self.cycles.iter_mut().max_by_key(|cycle| started(cycle))
    }

    /// The cycles in the order they started, the current one last.
    #[must_use]
    pub fn cycles_in_order(&self) -> Vec<&Cycle> {
        let mut cycles: Vec<&Cycle> = self.cycles.iter().collect();
        cycles.sort_by_key(|cycle| started(cycle));
        cycles
    }

    /// The pause not yet lifted, where the person paused the Assembly or, for a sub-assembly, its
    /// main's return did: an interruption is recorded only once it ended.
    #[must_use]
    pub fn open_pause(&self) -> Option<&Pause> {
        self.pauses.iter().find(|pause| pause.resumed.is_none())
    }

    /// The pause of `cause` not yet lifted.
    #[must_use]
    pub fn open_pause_by(&self, cause: Cause) -> Option<&Pause> {
        (self.pauses.iter()).find(|pause| pause.resumed.is_none() && Cause::from(pause.by) == cause)
    }
}
