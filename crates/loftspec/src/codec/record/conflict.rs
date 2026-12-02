//! The typed conflict record (F-34): what each side of a conflict holds, found from the
//! record that holds the conflict and the field path it names, so that a side is read and
//! written in the shape of that field (AC-860, RQ-220).

use crate::codec::schema;
use crate::codec::schema::{Item, Kind, Shape, field};

/// What each side of a conflict holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideShape {
    /// The key or value of the element a record follows on that side, or `first` (AC-861).
    Position,
    /// The record's key, or `null` on a side that deleted it.
    Record,
    /// The key of the record's parent on that side.
    Parent,
    /// A value in the shape of the field the path names.
    Field(Shape),
}

/// What each side of a conflict that `host` holds over `path` holds: `position`, `record`,
/// `parent`, or a field of `host`, dotted through the unkeyed records inside it
/// (`statement.shall`). None for a path that names no such field, or a field whose value holds
/// keyed records.
#[must_use]
pub fn side_shape(host: Kind, path: &str) -> Option<SideShape> {
    match path {
        field::POSITION => return Some(SideShape::Position),
        field::RECORD => return Some(SideShape::Record),
        field::PARENT => return Some(SideShape::Parent),
        _ => {}
    }
    let mut kind = host;
    let mut segments = path.split('.').peekable();
    while let Some(segment) = segments.next() {
        let (_, found) = schema::field_of(kind, segment)?;
        if segments.peek().is_none() {
            return holds_no_keyed_record(found.shape).then_some(SideShape::Field(found.shape));
        }
        match found.shape {
            Shape::One(Item::Record(inner)) if !schema::hosts_conflicts(inner) => kind = inner,
            _ => return None,
        }
    }
    None
}

/// Whether a value of `shape` holds no keyed record, so that a side never carries a key the
/// tree would count twice.
fn holds_no_keyed_record(shape: Shape) -> bool {
    match shape {
        Shape::One(Item::Record(kind)) | Shape::List(Item::Record(kind)) => !schema::is_keyed(kind),
        _ => true,
    }
}
