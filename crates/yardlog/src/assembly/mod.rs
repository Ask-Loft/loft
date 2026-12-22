//! What an Assembly does with its Yard Log, apart from any I/O: moving along its line as its Yard
//! Log changes, reading where it stands and where its gates stand, and what a move of its base
//! holds back until the person answers. The caller learns what only git and the machine know,
//! such as the branch's head, and passes it in as [`Facts`].

pub(crate) mod advance;
pub mod answered;
pub mod base_move;
pub mod checks;
pub mod figures;
pub mod gates;
pub mod labels;
pub mod parts;
pub mod qa;
pub mod reach;
pub mod returns;
pub mod shipped;
pub mod sizing;
pub mod standing;

use crate::record::assembly::{Accepted, Commit};
use crate::record::keys::Handle;
use base_move::BaseFacts;

/// What the caller learned for a write to an Assembly's Yard Log, which this crate cannot learn
/// itself: the person behind the session, the model its events last gave for the writing agent,
/// the branch's head commit, the commits the head reaches that it did not reach when the
/// current cycle started, the state root of the tree's specification, whether a sub-assembly's
/// `spec-change` view holds its part of its main's approved spec diff, and what git and the
/// specification say of its base.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The person, by git's `user.name` and `user.email`.
    pub person: Option<(String, String)>,
    pub model: Option<String>,
    pub head: Option<String>,
    pub commits: Vec<Commit>,
    /// The state root of the tree's specification as the write finds it, where the batch sends
    /// an approval serving spec approved, or `part` names a view, and the specification has one.
    pub state_root: Option<String>,
    /// Whether the write mirrors the agent's own list of tasks, which knows no spec node and
    /// gives no reason for a task it drops.
    pub mirrored: bool,
    /// The `spec-change` view a sub-assembly's batch records at Specify, where it holds the
    /// sub-assembly's part of its main's approved spec diff and no other change.
    pub part: Option<HeldPart>,
    /// What git and the specification say of the Assembly's base (the Feature "Follow the base").
    pub base: BaseFacts,
}

/// A sub-assembly's `spec-change` view that holds its part of its main Assembly's approved spec
/// diff and no other change, as the caller compared them (the Feature "Accept a sub-assembly's
/// part in its main"): the batch's `loft` block that records it, and the person's approval of the
/// main's spec diff, by which the sub-assembly's gate spec approved passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldPart {
    /// The id of the batch's `loft` block.
    pub view: Handle,
    pub accepted: Accepted,
}
