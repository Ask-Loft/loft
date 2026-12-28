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
pub mod returns;
pub mod sizing;
pub mod standing;
pub mod sub_assemblies;
pub mod titles;

use std::collections::BTreeMap;

use crate::actor::act::{Act, Time};
use crate::record::assembly::{Accepted, Assembly, Commit};
use crate::record::keys::Handle;
use crate::record::line::StationId;
use base_move::BaseFacts;

/// The number of `items`, or the most a `u32` holds where they are more.
pub(crate) fn count(items: usize) -> u32 {
    u32::try_from(items).unwrap_or(u32::MAX)
}

/// The recorded merge of `assembly`: the Act that recorded it and when it merged, which is when
/// the forge merged its pull request where the record of the merge says, else when the merge was
/// recorded; for a main Assembly shipped on its sub-assemblies' merges, that ship's Act and time.
#[must_use]
pub fn merge(assembly: &Assembly) -> Option<(&Act, Time)> {
    match (&assembly.merged, &assembly.shipped) {
        (Some(merged), _) => Some((&merged.act, merged.at.unwrap_or(merged.act.at))),
        (None, Some(shipped)) => Some((&shipped.act, shipped.act.at)),
        (None, None) => None,
    }
}

/// Whether `assembly` is shipped: not dropped, and its merge recorded or, where `on_base` says
/// so, its base branch holding its Yard Log.
#[must_use]
pub const fn is_shipped(assembly: &Assembly, on_base: bool) -> bool {
    assembly.dropped.is_none() && (assembly.merge_recorded() || on_base)
}

/// Whether `assembly` has ended: dropped, or its merge recorded, or, where `on_base` says so, its
/// base branch holding its Yard Log.
#[must_use]
pub const fn ended(assembly: &Assembly, on_base: bool) -> bool {
    assembly.dropped.is_some() || assembly.merge_recorded() || on_base
}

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
    /// The station each started sub-assembly that a batch's gap names stands at, by its number,
    /// as its own Yard Log gives it, where a worktree holds that Yard Log (the Feature "Raise a
    /// spec gap in the main").
    pub subs_at: BTreeMap<u32, StationId>,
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
