//! The copies of other documents' Interfaces under `spec/documents/`: read from their bytes
//! apart from the tree's records, so that their keys, names and edges never reach the tree's own
//! resolution, and written from what another document's published state holds.

use super::error::ReadError;
use super::files::Content;
use super::files::layout::read_tree;
use super::record::{Rec, Val};
use super::resolve::copies::read;
use super::resolve::resolve;
use super::schema::{Kind, field};
use super::{Files, write_content};
use crate::canonical::Digest;
use crate::copy::Copy;
use crate::hash::ContentHash;
use crate::identity::{Key, Label};
use crate::ids::InterfaceId;
use crate::node::Node;
use crate::paths::Role;
use crate::slug::Slug;

/// Why a copy could not be taken from another document's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyError {
    /// The state's files do not read.
    Unreadable(Vec<ReadError>),
    /// The state holds no Interface of that key.
    NotHeld(Key),
}

/// The copy of the Interface keyed `interface` that the files of another document's published
/// state hold, at `publish_sequence` and `state_root`, under `handle`.
///
/// # Errors
///
/// The files do not read, or hold no Interface of that key.
pub fn copy_of(
    handle: &Slug,
    owner: &Files,
    interface: Key,
    publish_sequence: u64,
    state_root: Digest,
) -> Result<Copy, CopyError> {
    let tree = read_tree(owner).map_err(CopyError::Unreadable)?;
    let document = resolve(&tree).map_err(CopyError::Unreadable)?;
    let id = InterfaceId::new(interface);
    let held = (document.interfaces.iter())
        .find(|held| held.id == Some(id))
        .ok_or(CopyError::NotHeld(interface))?;
    let source = Role::Interface {
        slug: held.slug.as_str().to_owned(),
    };
    let record = tree
        .record(&source.path())
        .expect("a read Interface has its file");
    let mut labels = Vec::new();
    Node::Interface(held).walk(&mut |node| {
        if let Some(id) = node.id()
            && let Some(label) = document.bindings.label_of_key(id.key())
        {
            labels.push(label_record(id.key(), label));
        }
    });
    let mut copy = Rec::new(Kind::Copy);
    copy.set_text(field::PUBLISH_SEQUENCE, publish_sequence.to_string());
    copy.set_text(field::STATE_ROOT, state_root.to_string());
    copy.set_text(field::INTERFACE_HASH, held.content_hash().to_string());
    copy.set(
        field::LABELS,
        Val::List(labels.into_iter().map(Val::Record).collect()),
    );
    copy.set(field::INTERFACE, Val::Record(record.clone()));
    let role = Role::Copy {
        handle: handle.as_str().to_owned(),
        slug: held.slug.as_str().to_owned(),
    };
    let path = role.path();
    let bytes = write_content(&path, role.clone(), Content::Record(copy));
    read(&path, &role, &bytes).map_err(|error| CopyError::Unreadable(vec![error]))
}

fn label_record(key: Key, label: Label) -> Rec {
    let mut record = Rec::new(Kind::CopyLabel);
    record.set_text(field::KEY, key.to_string());
    record.set_text(field::LABEL, label.to_string());
    record
}
