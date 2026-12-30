//! What each side of a conflict holds (F-34), found from the record that holds the conflict and
//! the field path it names, so that a side is read and written in the shape of that field
//! (AC-860, RQ-220).

use super::{Item, Kind, Shape, field, field_of, hosts_conflicts, is_keyed};

/// What each side of a conflict holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SideShape {
    /// The key or value of the element a record follows on that side, or `first` (AC-861).
    Position,
    /// The record's key, or `null` on a side that deleted it.
    Record,
    /// The key of the record's parent on that side.
    Parent,
    /// The name of the record's kind on that side.
    RecordKind,
    /// A value in the shape of the field the path names.
    Field(Shape),
}

/// What each side of a conflict that `host` holds over `path` holds: `position`, `record`,
/// `parent` or `recordKind`, which only a keyed record has, or a field of `host`, dotted through
/// the unkeyed records inside it (`statement.shall`). None for a path that names no such field,
/// or a field whose value holds keyed records.
#[must_use]
pub fn side_shape(host: Kind, path: &str) -> Option<SideShape> {
    let structural = match path {
        field::POSITION => Some(SideShape::Position),
        field::RECORD => Some(SideShape::Record),
        field::PARENT => Some(SideShape::Parent),
        field::RECORD_KIND => Some(SideShape::RecordKind),
        _ => None,
    };
    if structural.is_some() {
        return structural.filter(|_| is_keyed(host));
    }
    let mut kind = host;
    let mut segments = path.split('.').peekable();
    while let Some(segment) = segments.next() {
        let (_, found) = field_of(kind, segment)?;
        if segments.peek().is_none() {
            return holds_no_keyed_record(found.shape).then_some(SideShape::Field(found.shape));
        }
        match found.shape {
            Shape::One(Item::Record(inner)) if !hosts_conflicts(inner) => kind = inner,
            _ => return None,
        }
    }
    None
}

/// Whether a value of `shape` holds no keyed record, so that a side never carries a key the
/// tree would count twice.
fn holds_no_keyed_record(shape: Shape) -> bool {
    match shape {
        Shape::One(Item::Record(kind)) | Shape::List(Item::Record(kind)) => !is_keyed(kind),
        _ => true,
    }
}
