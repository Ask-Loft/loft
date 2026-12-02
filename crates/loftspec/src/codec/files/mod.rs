//! The files of a `spec/` tree, each read as the record its path names (F-6), and written
//! back in canonical layout.

pub(super) mod canon;
pub(super) mod layout;
pub(super) mod node_files;

use std::collections::{BTreeMap, BTreeSet};

use super::error::{Problem, ReadError};
use super::record::{Mode, Rec, check, to_out};
use super::schema::{self, Kind, field};
use crate::base::yaml::{self, Out, Position, Value};
use crate::paths::{LINT, Role, SpecPath};

/// The bytes of each file under `spec/`, by path.
pub type Files = BTreeMap<SpecPath, Vec<u8>>;

/// The record kind the file holds at its top level; none for the lint configuration,
/// which stage 5 reads, and for a copy, which the copies are read from apart.
pub(crate) const fn kind_of(role: &Role) -> Option<Kind> {
    match role {
        Role::Manifest => Some(Kind::Manifest),
        Role::Labels => Some(Kind::Labels),
        Role::Tags => Some(Kind::TagEntry),
        Role::Categories => Some(Kind::CategoryEntry),
        Role::Terms => Some(Kind::TermEntry),
        Role::Lint | Role::Copy { .. } => None,
        Role::Product { .. } => Some(Kind::Product),
        Role::Feature { .. } => Some(Kind::Feature),
        Role::Component { .. } => Some(Kind::RootComponent),
        Role::Interface { .. } => Some(Kind::Interface),
        Role::Decision { .. } => Some(Kind::Decision),
    }
}

/// One file's content: its records, or for the lint configuration and a copy its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Record(Rec),
    Registry(Vec<Rec>),
    Bytes(Vec<u8>),
}

impl Content {
    /// The records the file holds at its top level.
    pub fn records(&self) -> impl Iterator<Item = &Rec> {
        let records: &[Rec] = match self {
            Self::Record(record) => std::slice::from_ref(record),
            Self::Registry(entries) => entries,
            Self::Bytes(_) => &[],
        };
        records.iter()
    }

    /// The records the file holds at its top level, to change.
    pub fn records_mut(&mut self) -> impl Iterator<Item = &mut Rec> {
        let records: &mut [Rec] = match self {
            Self::Record(record) => std::slice::from_mut(record),
            Self::Registry(entries) => entries,
            Self::Bytes(_) => &mut [],
        };
        records.iter_mut()
    }
}

/// Every file of a tree, checked, by path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tree {
    pub files: BTreeMap<SpecPath, (Role, Content)>,
}

impl Tree {
    /// The record a path holds.
    #[must_use]
    pub fn record(&self, path: &SpecPath) -> Option<&Rec> {
        match self.files.get(path) {
            Some((_, Content::Record(record))) => Some(record),
            _ => None,
        }
    }

    /// The records of each file of one role, in path order.
    pub fn records<'a>(
        &'a self,
        wanted: impl Fn(&Role) -> bool + 'a,
    ) -> impl Iterator<Item = (&'a SpecPath, &'a Role, &'a Rec)> + 'a {
        self.files
            .iter()
            .filter(move |(_, (role, _))| wanted(role))
            .filter_map(|(path, (role, content))| match content {
                Content::Record(record) => Some((path, role, record)),
                _ => None,
            })
    }

    /// The entries of a registry file; none when the file is absent.
    #[must_use]
    pub fn registry(&self, name: &str) -> &[Rec] {
        match self.files.get(&SpecPath::new(name)) {
            Some((_, Content::Registry(entries))) => entries,
            _ => &[],
        }
    }
}

/// Reads one file as the record or registry its path names.
pub(crate) fn read_file(
    path: &SpecPath,
    bytes: &[u8],
    mode: Mode,
) -> Result<(Role, Content), ReadError> {
    let role = Role::of(path).ok_or_else(|| ReadError::at(path, None, Problem::UnknownFile))?;
    let node = yaml::read(bytes).map_err(|error| ReadError::yaml(path, error))?;
    let Some(kind) = kind_of(&role) else {
        return Ok((role, Content::Bytes(bytes.to_vec())));
    };
    let content = match node {
        None if role.is_registry() => Content::Registry(Vec::new()),
        None => {
            return Err(ReadError::at(
                path,
                None,
                Problem::Expected("a record; the file is empty"),
            ));
        }
        Some(node) if role.is_registry() => {
            let Value::Sequence(items) = &node.value else {
                return Err(ReadError::at(
                    path,
                    Some(node.position),
                    Problem::Expected("a list of entries"),
                ));
            };
            let entries = items
                .iter()
                .map(|item| check(item, kind, mode))
                .collect::<Result<_, _>>()
                .map_err(|located| located.into_error(path))?;
            Content::Registry(entries)
        }
        Some(node) => {
            Content::Record(check(&node, kind, mode).map_err(|located| located.into_error(path))?)
        }
    };
    Ok((role, content))
}

/// Each file of the tree in canonical layout.
#[must_use]
pub fn write_files(tree: &Tree) -> Files {
    tree.files
        .iter()
        .map(|(path, (_, content))| match out(content) {
            Ok(out) => (path.clone(), yaml::write(&out).into_bytes()),
            Err(bytes) => (path.clone(), bytes.to_vec()),
        })
        .collect()
}

/// A key where the writer wrote it: its file, its text and the position of its value.
pub(super) type WrittenKey<'p> = (&'p SpecPath, String, Position);

/// Each file of the tree in canonical layout, as [`write_files`] writes it, with the text and
/// the position of every key a keyed record of each file carries, file by file in path order and
/// within a file in the order written. A key that no keyed record carries, such as a binding's
/// in `spec/labels.yaml` or another document's in the manifest's `documents`, gives none.
pub(super) fn write_files_keyed(tree: &Tree) -> (Files, Vec<WrittenKey<'_>>) {
    let mut files = Files::new();
    let mut keys = Vec::new();
    for (path, (_, content)) in &tree.files {
        let out = match out(content) {
            Ok(out) => out,
            Err(bytes) => {
                files.insert(path.clone(), bytes.to_vec());
                continue;
            }
        };
        let (text, found) = yaml::write_keyed(&out);
        let carried: BTreeSet<&str> = keyed_records(content.records())
            .into_iter()
            .filter_map(|record| record.text(field::KEY))
            .collect();
        let found = found
            .into_iter()
            .filter(|(key, _)| carried.contains(key.as_str()));
        keys.extend(found.map(|(key, at)| (path, key, at)));
        files.insert(path.clone(), text.into_bytes());
    }
    (files, keys)
}

/// A record file's or a registry's content as the writer lays it out, or the bytes of the lint
/// configuration, which is written as it was read.
fn out(content: &Content) -> Result<Out, &[u8]> {
    match content {
        Content::Record(record) => Ok(to_out(record)),
        Content::Registry(entries) => Ok(Out::Sequence(entries.iter().map(to_out).collect())),
        Content::Bytes(bytes) => Err(bytes),
    }
}

/// Every keyed record of the record trees `roots`, with its key when it has one, depth first.
pub(crate) fn keyed_records<'a>(roots: impl IntoIterator<Item = &'a Rec>) -> Vec<&'a Rec> {
    let mut found = Vec::new();
    for root in roots {
        keyed(root, &mut found);
    }
    found
}

fn keyed<'a>(record: &'a Rec, found: &mut Vec<&'a Rec>) {
    if schema::is_keyed(record.kind) {
        found.push(record);
    }
    // A conflict's sides hold no keyed record (`side_shape`), and conflicts are no child.
    for child in record.children() {
        keyed(child, found);
    }
}

/// The text of a tree's `spec/lint.yaml`; none for a tree without the file.
///
/// # Errors
///
/// The file is not UTF-8: the error names it and the byte offset of the first invalid sequence,
/// as the reader names it (RQ-65).
pub fn lint_configuration(files: &Files) -> Result<Option<&str>, ReadError> {
    let path = SpecPath::new(LINT);
    let Some(bytes) = files.get(&path) else {
        return Ok(None);
    };
    (yaml::utf8(bytes).map(Some)).map_err(|error| ReadError::yaml(&path, error))
}

#[cfg(test)]
mod tests {
    use super::kind_of;
    use crate::paths::Role;

    #[test]
    fn a_role_is_kept_as_bytes_exactly_when_it_holds_no_record() {
        let name = || "a".to_owned();
        let roles = [
            Role::Manifest,
            Role::Labels,
            Role::Tags,
            Role::Categories,
            Role::Terms,
            Role::Lint,
            Role::Product { product: name() },
            Role::Feature {
                product: name(),
                group: name(),
                feature: name(),
            },
            Role::Component { slug: name() },
            Role::Interface { slug: name() },
            Role::Decision { slug: name() },
            Role::Copy {
                handle: name(),
                slug: name(),
            },
        ];
        for role in roles {
            // A new role fails to compile here until it joins the list above.
            match role {
                Role::Manifest
                | Role::Labels
                | Role::Tags
                | Role::Categories
                | Role::Terms
                | Role::Lint
                | Role::Product { .. }
                | Role::Feature { .. }
                | Role::Component { .. }
                | Role::Interface { .. }
                | Role::Decision { .. }
                | Role::Copy { .. } => {}
            }
            let holds_record = kind_of(&role).is_some();
            assert_eq!(role.is_bytes(), !holds_record, "{role:?}");
            let copy = matches!(role, Role::Copy { .. });
            assert_eq!(role.is_written(), holds_record || copy, "{role:?}");
        }
    }
}
