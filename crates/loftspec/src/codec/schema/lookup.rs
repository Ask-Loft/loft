//! What the tables say of each kind of record: its fields, one field by name, and whether it is
//! keyed or may hold conflicts.

use super::{Field, Kind, Supply, tables};

/// The fields of `kind` in the Format's order.
#[must_use]
pub const fn fields_of(kind: Kind) -> &'static [Field] {
    tables::fields(kind)
}

/// A field of `kind`, by name, with its place in the Format's order.
#[must_use]
pub fn field_of(kind: Kind, name: &str) -> Option<(usize, &'static Field)> {
    fields_of(kind)
        .iter()
        .enumerate()
        .find(|(_, field)| field.name == name)
}

/// Whether a record of `kind` carries its own key, which the formatter mints when it is missing
/// (RQ-3, RQ-218).
#[must_use]
pub const fn is_keyed(kind: Kind) -> bool {
    let fields = fields_of(kind);
    let mut index = 0;
    while index < fields.len() {
        if matches!(fields[index].supply, Some(Supply::MintKey)) {
            return true;
        }
        index += 1;
    }
    false
}

/// Whether a record of `kind` may hold a `conflicts` list: every keyed record, the manifest and
/// the bindings record (RQ-172).
#[must_use]
pub const fn hosts_conflicts(kind: Kind) -> bool {
    is_keyed(kind) || matches!(kind, Kind::Manifest | Kind::Labels)
}
