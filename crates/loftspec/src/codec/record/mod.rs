//! A record checked against its kind's schema: its fields known, none repeated, the required
//! ones present, each value of its field's shape and syntax, held in the Format's field order
//! (RQ-30, RQ-34). Formatting, reading and writing all pass through it. A field of a record is
//! also named by its path from the record, dotted through the unkeyed records inside it, as a
//! conflict names it (`statement.shall`).

mod check;
mod ext;
mod foreign;
mod print;
mod variants;

use super::schema::{self, Kind, field};
pub(crate) use check::check;
pub(crate) use foreign::reference_kind;
pub(crate) use print::to_out;

use crate::base::content::ext::Ext;
use crate::base::yaml::Position;
use crate::identity::Key;

/// How strictly a record is read: every role but the formatter requires keys and slugs; the
/// formatter accepts their absence and supplies them (RQ-59, RQ-213).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Strict,
    Formatting,
}

/// A checked record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rec {
    pub kind: Kind,
    pub position: Position,
    /// The fields present, in the Format's order.
    pub fields: Vec<(&'static str, Val)>,
    /// The conflict records it holds, apart from its fields: only a record of a kind for which
    /// [`schema::hosts_conflicts`] holds has any, and the writer puts them after every other
    /// field (AC-862).
    pub conflicts: Vec<ConflictRec>,
}

/// A conflict record (RQ-125): the path of the field it names, and each side's value in the
/// shape of that field; a side on which the field is absent has none (AC-859).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRec {
    pub field: String,
    pub base: Option<Val>,
    pub ours: Option<Val>,
    pub theirs: Option<Val>,
}

impl ConflictRec {
    /// A conflict over the field at `field`, with its sides in the Format's order: base, ours,
    /// theirs.
    #[must_use]
    pub fn new(field: impl Into<String>, [base, ours, theirs]: [Option<Val>; 3]) -> Self {
        Self {
            field: field.into(),
            base,
            ours,
            theirs,
        }
    }

    /// The sides by name, in the Format's order: `base`, `ours`, `theirs` (AC-857).
    #[must_use]
    pub fn sides(&self) -> [(&'static str, Option<&Val>); 3] {
        [
            (field::BASE, self.base.as_ref()),
            (field::OURS, self.ours.as_ref()),
            (field::THEIRS, self.theirs.as_ref()),
        ]
    }

    /// The side named `name`, to set.
    pub fn side_mut(&mut self, name: &str) -> Option<&mut Option<Val>> {
        match name {
            field::BASE => Some(&mut self.base),
            field::OURS => Some(&mut self.ours),
            field::THEIRS => Some(&mut self.theirs),
            _ => None,
        }
    }
}

/// A checked field value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Scalar {
        text: String,
        position: Position,
    },
    Record(Rec),
    List(Vec<Val>),
    /// YAML's plain `null`: the side of a conflict that deleted the record.
    Null {
        position: Position,
    },
    /// A node's extension data.
    Ext {
        value: Ext,
        position: Position,
    },
}

impl Val {
    /// A scalar the writer or formatter supplies, with no position in a source file.
    #[must_use]
    pub fn scalar(text: &(impl std::fmt::Display + ?Sized)) -> Self {
        Self::Scalar {
            text: text.to_string(),
            position: Position::new(1, 1),
        }
    }

    /// The scalar's text.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Scalar { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The records the value holds: itself, or a list's records.
    pub fn records(&self) -> impl Iterator<Item = &Rec> {
        let items: &[Self] = match self {
            Self::List(items) => items,
            other => std::slice::from_ref(other),
        };
        items.iter().filter_map(|item| match item {
            Self::Record(record) => Some(record),
            _ => None,
        })
    }

    /// The records the value holds, to change.
    pub fn records_mut(&mut self) -> impl Iterator<Item = &mut Rec> {
        let items: &mut [Self] = match self {
            Self::List(items) => items,
            other => std::slice::from_mut(other),
        };
        items.iter_mut().filter_map(|item| match item {
            Self::Record(record) => Some(record),
            _ => None,
        })
    }

    #[must_use]
    pub const fn position(&self) -> Option<Position> {
        match self {
            Self::Scalar { position, .. }
            | Self::Null { position }
            | Self::Ext { position, .. } => Some(*position),
            Self::Record(record) => Some(record.position),
            Self::List(_) => None,
        }
    }
}

impl Rec {
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            position: Position::new(1, 1),
            fields: Vec::new(),
            conflicts: Vec::new(),
        }
    }

    /// A field's value. Naming a field the kind does not define is a programming error.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Val> {
        debug_assert!(
            schema::field_of(self.kind, name).is_some(),
            "{:?} has no field {name}",
            self.kind
        );
        self.fields
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, value)| value)
    }

    /// A field's value, to change.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Val> {
        debug_assert!(
            schema::field_of(self.kind, name).is_some(),
            "{:?} has no field {name}",
            self.kind
        );
        self.fields
            .iter_mut()
            .find(|(field, _)| *field == name)
            .map(|(_, value)| value)
    }

    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.get(name).and_then(Val::text)
    }

    /// The key the record carries; none where its `key` field is absent or holds no key. Asking
    /// a kind that defines no `key` field is a programming error.
    #[must_use]
    pub fn key(&self) -> Option<Key> {
        self.text(field::KEY).and_then(|text| Key::parse(text).ok())
    }

    #[must_use]
    pub fn record(&self, name: &str) -> Option<&Self> {
        match self.get(name) {
            Some(Val::Record(record)) => Some(record),
            _ => None,
        }
    }

    /// The entries of a list field; none when the field is absent (AC-799).
    #[must_use]
    pub fn list(&self, name: &str) -> &[Val] {
        match self.get(name) {
            Some(Val::List(items)) => items,
            _ => &[],
        }
    }

    /// The records of a list field.
    pub fn records(&self, name: &str) -> impl Iterator<Item = &Self> {
        self.list(name).iter().flat_map(Val::records)
    }

    /// The records inside this record's fields.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.fields.iter().flat_map(|(_, value)| value.records())
    }

    /// The records inside this record's fields, to change.
    pub fn children_mut(&mut self) -> impl Iterator<Item = &mut Self> {
        self.fields
            .iter_mut()
            .flat_map(|(_, value)| value.records_mut())
    }

    /// The entries of a list field, to change; an absent field is added empty.
    pub fn list_mut(&mut self, name: &'static str) -> &mut Vec<Val> {
        if self.get(name).is_none() {
            self.set(name, Val::List(Vec::new()));
        }
        match self.get_mut(name) {
            Some(Val::List(items)) => items,
            _ => unreachable!("{name} is a list field"),
        }
    }

    /// Sets a field, keeping the Format's order.
    pub fn set(&mut self, name: &'static str, value: Val) {
        let place = |field: &str| {
            schema::field_of(self.kind, field)
                .expect("a field the schema defines")
                .0
        };
        let at = place(name);
        match self.fields.iter().position(|(field, _)| place(field) >= at) {
            Some(index) if self.fields[index].0 == name => self.fields[index].1 = value,
            Some(index) => self.fields.insert(index, (name, value)),
            None => self.fields.push((name, value)),
        }
    }

    /// Sets a scalar field.
    pub fn set_text(&mut self, name: &'static str, text: impl Into<String>) {
        let position = self.position;
        self.set(
            name,
            Val::Scalar {
                text: text.into(),
                position,
            },
        );
    }
}

impl Rec {
    /// The value of the field at `path`; none where the path leads to no value.
    #[must_use]
    pub(crate) fn at_path(&self, path: &str) -> Option<&Val> {
        let (head, rest) = split(path);
        schema::field_of(self.kind, head)?;
        let value = self.get(head)?;
        match (rest, value) {
            (None, value) => Some(value),
            (Some(rest), Val::Record(inner)) => inner.at_path(rest),
            _ => None,
        }
    }

    /// Sets the field at `path` to `value`, or leaves it out for none; whether the path names a
    /// field of this record or of an unkeyed record it holds.
    pub(crate) fn set_at_path(&mut self, path: &str, value: Option<Val>) -> bool {
        let (head, rest) = split(path);
        let Some((_, field)) = schema::field_of(self.kind, head) else {
            return false;
        };
        let name = field.name;
        match (rest, value) {
            (None, Some(value)) => self.set(name, value),
            (None, None) => self.fields.retain(|(each, _)| *each != name),
            (Some(rest), value) => {
                return match self.get_mut(name) {
                    Some(Val::Record(inner)) => inner.set_at_path(rest, value),
                    _ => false,
                };
            }
        }
        true
    }

    /// The record that holds the field at `path`: this record, or the unkeyed record inside it
    /// that the path leads through.
    #[must_use]
    pub(crate) fn holder_of(&self, path: &str) -> Option<&Self> {
        match holder_path(path) {
            "" => Some(self),
            parent => match self.at_path(parent)? {
                Val::Record(inner) => Some(inner),
                _ => None,
            },
        }
    }
}

/// The path of the record that holds the field at `path`; empty for the record itself.
pub(crate) fn holder_path(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(parent, _)| parent)
}

/// The first segment of a path, and the rest after its dot.
fn split(path: &str) -> (&str, Option<&str>) {
    match path.split_once('.') {
        Some((head, rest)) => (head, Some(rest)),
        None => (path, None),
    }
}

/// Whether the fields a record of `kind` takes depend on one of their values.
pub(crate) const fn has_variants(kind: Kind) -> bool {
    variants::discriminant(kind).is_some()
}

/// Whether a record holds exactly the fields its variant takes (RQ-220's variants).
pub(crate) fn variant_holds(record: &Rec) -> bool {
    variants::check(record).is_ok()
}
