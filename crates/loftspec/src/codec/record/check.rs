//! Checking a node against its kind's schema, field by field and conflict by conflict: one
//! recursion, since a conflict's side holds a value of the field it names and a value can hold
//! a record.

use super::conflict::{SideShape, side_shape};
use super::foreign::{barred_crossing, foreign, foreign_kind};
use super::{ConflictRec, Mode, Rec, Val};
use crate::canonical::Digest;
use crate::codec::error::{Located, Problem};
use crate::codec::schema;
use crate::codec::schema::{Field, Item, Kind, Scalar, Shape, field};
use crate::identity::{Key, Label};
use crate::names::{CategoryName, TagName};
use crate::slug::Slug;
use crate::yaml::{self, Position, Style, Value};

/// Checks a node as a record of `kind`.
pub(crate) fn check(node: &yaml::Node, kind: Kind, mode: Mode) -> Result<Rec, Located> {
    let Value::Mapping(entries) = &node.value else {
        return Err(located(
            node.position,
            Problem::Expected("a mapping of fields"),
        ));
    };
    let mut record = Rec {
        kind,
        position: node.position,
        fields: Vec::with_capacity(entries.len()),
        conflicts: Vec::new(),
    };
    for entry in entries {
        if entry.key == field::CONFLICTS && schema::hosts_conflicts(kind) {
            record.conflicts = check_conflicts(&entry.value, kind, mode)?;
            continue;
        }
        let Some((_, field)) = schema::field_of(kind, &entry.key) else {
            return Err(located(
                entry.key_position,
                Problem::UnknownField(entry.key.clone()),
            ));
        };
        if let Some(at) = barred_crossing(&entry.value, field) {
            return Err(located(at, Problem::NotCrossing(field.name)));
        }
        let value = check_shape(&entry.value, field.shape, mode)?;
        record.fields.push((field.name, value));
    }
    for field in schema::fields_of(kind) {
        if field.required && record.get(field.name).is_none() && !may_lack(field, mode) {
            return Err(located(node.position, Problem::MissingField(field.name)));
        }
    }
    record
        .fields
        .sort_by_cached_key(|(name, _)| schema::field_of(kind, name).map(|(at, _)| at));
    super::variants::check(&record)?;
    Ok(record)
}

/// Whether a required field may be missing in this mode: one the formatter supplies.
fn may_lack(field: &Field, mode: Mode) -> bool {
    mode == Mode::Formatting && field.supply.is_some()
}

fn located(position: Position, problem: Problem) -> Located {
    Located { position, problem }
}

pub(crate) fn check_shape(node: &yaml::Node, shape: Shape, mode: Mode) -> Result<Val, Located> {
    match shape {
        Shape::One(item) => check_item(node, item, mode),
        Shape::List(item) => match &node.value {
            Value::Sequence(items) => items
                .iter()
                .map(|item_node| check_item(item_node, item, mode))
                .collect::<Result<_, _>>()
                .map(Val::List),
            Value::Empty => Ok(Val::List(Vec::new())),
            _ => Err(located(node.position, Problem::Expected("a list"))),
        },
    }
}

fn check_item(node: &yaml::Node, item: Item, mode: Mode) -> Result<Val, Located> {
    match item {
        Item::Scalar(Scalar::Ref(_)) | Item::NodeRef if foreign(node) => {
            check(node, foreign_kind(node, mode)?, mode).map(Val::Record)
        }
        Item::Scalar(Scalar::Ref(_)) | Item::NodeRef if written_by_name(node) => match mode {
            Mode::Formatting => check(node, Kind::ByName, mode).map(Val::Record),
            Mode::Strict => Err(located(node.position, Problem::ByName)),
        },
        Item::Scalar(scalar) => check_scalar(node, scalar),
        Item::Record(kind) => check(node, kind, mode).map(Val::Record),
        Item::Ext => super::ext::check(node),
        Item::NodeRef => match &node.value {
            Value::Mapping(_) => check(node, Kind::FormerLabel, mode).map(Val::Record),
            _ => check_scalar(node, Scalar::Key),
        },
    }
}

/// Whether a reference is written as a record naming its target.
fn written_by_name(node: &yaml::Node) -> bool {
    matches!(&node.value, Value::Mapping(entries) if entries.iter().any(|entry| entry.key == field::NAME))
}

pub(crate) fn check_scalar(node: &yaml::Node, scalar: Scalar) -> Result<Val, Located> {
    let Value::Scalar(value) = &node.value else {
        return Err(located(node.position, Problem::Expected(describe(scalar))));
    };
    let text = &value.text;
    let single_line = value.style != Style::Literal;
    let valid = match scalar {
        Scalar::Text => true,
        Scalar::Key | Scalar::Ref(_) => single_line && Key::parse(text).is_ok(),
        Scalar::Label => single_line && Label::parse(text).is_ok(),
        Scalar::Slug => single_line && Slug::parse(text).is_ok(),
        Scalar::Tag => single_line && TagName::parse(text).is_ok(),
        Scalar::Category => single_line && CategoryName::parse(text).is_ok(),
        Scalar::Digest => single_line && text.parse::<Digest>().is_ok(),
        Scalar::Integer => {
            value.style == Style::Plain
                && text.parse::<u64>().is_ok_and(|number| number > 0)
                && !text.starts_with('0')
        }
        Scalar::Enum(values) => single_line && values.contains(&text.as_str()),
        Scalar::Identifier => single_line && !text.is_empty() && !text.contains('\n'),
        Scalar::Flag => value.style == Style::Plain && text == "true",
    };
    if !valid {
        return Err(located(
            node.position,
            Problem::Invalid {
                value: text.clone(),
                expected: describe(scalar),
            },
        ));
    }
    Ok(Val::Scalar {
        text: text.clone(),
        position: node.position,
    })
}

const fn describe(scalar: Scalar) -> &'static str {
    match scalar {
        Scalar::Key | Scalar::Ref(_) => "a lowercase hyphenated UUID",
        Scalar::Label => "a label",
        Scalar::Slug => "a slug",
        Scalar::Tag => "a tag name",
        Scalar::Category => "a category name",
        Scalar::Digest => "a SHA-256 digest in lowercase hexadecimal",
        Scalar::Integer => "a positive integer",
        Scalar::Enum(_) => "a value the field defines",
        Scalar::Identifier => "an identifier",
        Scalar::Flag => "`true`",
        Scalar::Text => "text",
    }
}

/// Checks the `conflicts` list of a record of `host`.
fn check_conflicts(node: &yaml::Node, host: Kind, mode: Mode) -> Result<Vec<ConflictRec>, Located> {
    let items = match &node.value {
        Value::Sequence(items) => items.as_slice(),
        Value::Empty => &[],
        _ => return Err(located_at(node, Problem::Expected("a list"))),
    };
    items
        .iter()
        .map(|item| check_conflict(item, host, mode))
        .collect()
}

fn check_conflict(node: &yaml::Node, host: Kind, mode: Mode) -> Result<ConflictRec, Located> {
    let Value::Mapping(entries) = &node.value else {
        return Err(located_at(node, Problem::Expected("a mapping of fields")));
    };
    let path = entries
        .iter()
        .find(|entry| entry.key == field::FIELD)
        .ok_or_else(|| located_at(node, Problem::MissingField(field::FIELD)))?;
    let named = check_scalar(&path.value, Scalar::Identifier)?;
    let text = named.text().unwrap_or_default();
    let shape = side_shape(host, text).ok_or_else(|| {
        located_at(
            &path.value,
            Problem::Invalid {
                value: text.to_owned(),
                expected: "a field of the record that holds the conflict",
            },
        )
    })?;
    let mut conflict = ConflictRec::new(text, [None, None, None]);
    for entry in entries.iter().filter(|entry| entry.key != field::FIELD) {
        let Some(side) = conflict.side_mut(&entry.key) else {
            return Err(Located {
                position: entry.key_position,
                problem: Problem::UnknownField(entry.key.clone()),
            });
        };
        *side = Some(check_side(&entry.value, shape, mode)?);
    }
    Ok(conflict)
}

fn check_side(node: &yaml::Node, shape: SideShape, mode: Mode) -> Result<Val, Located> {
    match shape {
        SideShape::Position => check_scalar(node, Scalar::Identifier),
        SideShape::Record if is_null(node) => Ok(Val::Null {
            position: node.position,
        }),
        SideShape::Record | SideShape::Parent => check_scalar(node, Scalar::Key),
        SideShape::Field(shape) => check_shape(node, shape, mode),
    }
}

/// Whether a node is YAML's plain `null`; a quoted `"null"` is text.
fn is_null(node: &yaml::Node) -> bool {
    matches!(&node.value, Value::Scalar(scalar) if scalar.style == Style::Plain && scalar.text == "null")
}

fn located_at(node: &yaml::Node, problem: Problem) -> Located {
    Located {
        position: node.position,
        problem,
    }
}
