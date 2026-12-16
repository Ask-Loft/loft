//! A commit as the rules read it: what git gives of it, and of its change to `CHANGELOG.md`.

/// One commit the branch adds: its id, its parents, the first first, its subject, the paths it
/// changes, each from the top level, and, where it changes `CHANGELOG.md`, what the rules read of
/// that change. A merge's paths are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub subject: String,
    pub files: Vec<String>,
    pub changelog: Option<Changelog>,
}

/// A commit's change of `CHANGELOG.md`: the file at its first parent and at the commit, and the
/// version of `loft` at the commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changelog {
    pub before: String,
    pub after: String,
    pub version: String,
}
