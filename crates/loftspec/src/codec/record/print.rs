//! A checked record as the writer lays it out, conflicts included: one recursion, since a
//! conflict's side holds a value of the field it names and a value can hold a record.

use super::conflict::{SideShape, side_shape};
use super::{ConflictRec, Rec, Val};
use crate::codec::schema;
use crate::codec::schema::{Item, Kind, Scalar, Shape, field};
use crate::yaml::Out;

/// The record as the writer lays it out: its fields in order, an empty list left out
/// (AC-798), each scalar in the style its shape gives, then its conflicts (AC-862).
#[must_use]
pub fn to_out(record: &Rec) -> Out {
    let mut fields: Vec<_> = record
        .fields
        .iter()
        .filter(|(_, value)| !matches!(value, Val::List(items) if items.is_empty()))
        .map(|(name, value)| {
            let (_, field) =
                schema::field_of(record.kind, name).expect("a field the schema defines");
            (field.name, value_out(value, field.shape))
        })
        .collect();
    if !record.conflicts.is_empty() {
        let conflicts = conflicts_out(&record.conflicts, record.kind);
        fields.push((field::CONFLICTS, conflicts));
    }
    Out::Mapping(fields)
}

pub(crate) fn value_out(value: &Val, shape: Shape) -> Out {
    match (shape, value) {
        (Shape::List(item), Val::List(items)) => {
            Out::Sequence(items.iter().map(|entry| item_out(entry, item)).collect())
        }
        (Shape::One(item), _) => item_out(value, item),
        (Shape::List(_), _) => unreachable!("a checked list"),
    }
}

fn item_out(value: &Val, item: Item) -> Out {
    match value {
        Val::Record(record) => to_out(record),
        Val::Scalar { text, .. } => match item {
            Item::Scalar(Scalar::Text) => Out::Text(text.clone()),
            Item::Scalar(Scalar::Integer) => Out::Integer(text.parse().expect("a checked integer")),
            Item::Scalar(Scalar::Flag) => Out::Plain(text.clone()),
            _ => Out::Token(text.clone()),
        },
        Val::Null { .. } => Out::Null,
        Val::Ext { value, .. } => super::ext::ext_out(value),
        Val::List(_) => unreachable!("lists do not nest"),
    }
}

/// The `conflicts` list of a record of `host` as the writer lays it out: each conflict's
/// fields in the Format's order, each side in the shape of the field it names (AC-857).
fn conflicts_out(conflicts: &[ConflictRec], host: Kind) -> Out {
    Out::Sequence(
        conflicts
            .iter()
            .map(|conflict| conflict_out(conflict, host))
            .collect(),
    )
}

fn conflict_out(conflict: &ConflictRec, host: Kind) -> Out {
    let shape =
        side_shape(host, &conflict.field).expect("a conflict the reader or the merge checked");
    let sides = conflict
        .sides()
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, side_out(value, shape))));
    let path = (field::FIELD, Out::Token(conflict.field.clone()));
    Out::Mapping(std::iter::once(path).chain(sides).collect())
}

fn side_out(value: &Val, shape: SideShape) -> Out {
    match (shape, value) {
        (_, Val::Null { .. }) => Out::Null,
        (SideShape::Field(shape), _) => value_out(value, shape),
        (SideShape::Position | SideShape::Record | SideShape::Parent, _) => {
            Out::Token(value.text().unwrap_or_default().to_owned())
        }
    }
}
