//! What an Assembly does with its Yard Log, apart from any I/O: moving along its line as its Yard
//! Log changes, and reading where it stands and where its gates stand. The caller learns what
//! only git and the machine know, such as the branch's head, and passes it in as [`Facts`].

pub(crate) mod advance;
pub mod answered;
pub mod checks;
pub mod figures;
pub mod gates;
pub mod labels;
pub mod parts;
pub mod placement;
pub mod qa;
pub mod returns;
pub mod shipped;
pub mod sizing;
pub mod standing;

use crate::record::assembly::Commit;

/// What the caller learned for a write to an Assembly's Yard Log, which this crate cannot learn
/// itself: the person behind the session, the model its events last gave for the writing agent,
/// the branch's head commit, the commits the head reaches that it did not reach when the
/// current cycle started, and the state root of the tree's specification.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The person, by git's `user.name` and `user.email`.
    pub person: Option<(String, String)>,
    pub model: Option<String>,
    pub head: Option<String>,
    pub commits: Vec<Commit>,
    /// The state root of the tree's specification as the write finds it, where the batch sends
    /// an approval serving spec approved and the specification has one.
    pub state_root: Option<String>,
    /// Whether the write mirrors the agent's own list of tasks, which knows no spec node and
    /// gives no reason for a task it drops.
    pub mirrored: bool,
}
