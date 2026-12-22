//! The spec nodes a move of an Assembly's base changes (the Feature "Follow the base"): `spec/` at
//! the branch's merge base with its base compared with `spec/` at the base's tip, as git holds
//! them, node by node and decision by decision, by what each says itself, its children left out,
//! as `loft status` compares them. Each comes with its kind, its name and the nodes above it, as
//! the tip holds it, or as the merge base held it where the move removes it.

use std::path::Path;

use loftspec_store::repository::GitCommand;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::standing::behind::MovedNode;

use super::{Placed, changes};
use crate::tree::base;

/// Each node and decision that the specification at the commit `to` adds, changes or removes
/// against the one at the commit `from`, under `tree`: the nodes, then the decisions.
///
/// # Errors
///
/// `spec/` at either commit does not read; the message says which.
pub fn moved(tree: &Path, (from, to): (&str, &str)) -> Result<Vec<MovedNode>, String> {
    let git = GitCommand::default();
    let spec_at = |commit| base::document_at(&git, tree, commit, "`spec/`");
    let (then, now) = (spec_at(from)?, spec_at(to)?);
    let (was, is) = (Placed::of(&then), Placed::of(&now));
    let nodes = changes(&then, &now).into_iter().map(|(key, touch)| {
        let placed = if touch == Touch::Removed { &was } else { &is };
        let (kind, name) = placed.get(key).map_or(("node", String::new()), |found| {
            (found.kind, found.name.clone())
        });
        MovedNode {
            key,
            kind: kind.to_owned(),
            name,
            touch,
            above: placed.above(key),
        }
    });
    Ok(nodes.collect())
}
