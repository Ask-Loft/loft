//! Where the branch stood in git at the last write of its Yard Log, `git.yaml` (the Feature "Keep
//! the branch's position in git"): the branch, the commit its head named, the base branch and the
//! commit where the two parted, with the time of the write that saved it. A write saves it again
//! only where the position has changed, and the merge driver takes one copy whole, the later.

use loft_common::yaml::{self, Node, Out};

use super::acts::{text, token};
use super::reader::{Fields, Read, at};
use super::{FileError, parse};
use crate::actor::act::Time;

/// The file's name in Yard Log's folder.
pub const FILE: &str = "git.yaml";
/// The format the file names.
pub const FORMAT: &str = "yardgit/1";
/// The number [`FORMAT`] ends with, which the key of the state of a `git.yaml` holds.
pub(super) const NUMBER: u64 = 1;

/// The branch's position in git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub branch: String,
    /// The full id of the commit the branch's head names.
    pub head: String,
    /// The base branch that Yard Log's root holds.
    pub base: String,
    /// The full id of the merge base of `head` and `base`: none where `base` names nothing git
    /// resolves, or shares no history with `head`.
    pub merge_base: Option<String>,
}

/// The text of `git.yaml` holding `position`, saved by the write whose Act is at `at`.
#[must_use]
pub fn write(position: &Position, at: Time) -> String {
    let merge_base = position.merge_base.as_ref().map_or(Out::Null, token);
    yaml::write(&Out::Mapping(vec![
        ("format", Out::Token(FORMAT.to_owned())),
        ("branch", text(&position.branch)),
        ("head", token(&position.head)),
        ("base", text(&position.base)),
        ("mergeBase", merge_base),
        ("at", token(&at)),
    ]))
}

/// What a `git.yaml` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// The position, with the time of the write that saved it.
    Position(Position, Time),
    /// A file of the format it names, not [`FORMAT`].
    Other(String),
}

/// What a `git.yaml` holds.
///
/// # Errors
///
/// The file does not read, or a field of [`FORMAT`] is missing or not of its kind.
pub fn read(bytes: &[u8]) -> Result<Kept, FileError> {
    let node = parse(FILE, bytes)?;
    fields(&node).map_err(in_file)
}

/// When the write that saved a `git.yaml` of [`FORMAT`] was made, as the merge driver compares
/// two copies.
///
/// # Errors
///
/// The file does not read, names another format, or a field is missing or not of its kind.
pub fn saved_at(bytes: &[u8]) -> Result<Time, FileError> {
    saved_in(&parse(FILE, bytes)?)
}

/// [`saved_at`] of a file that reads as `node`.
pub(super) fn saved_in(node: &Node) -> Result<Time, FileError> {
    match fields(node).map_err(in_file)? {
        Kept::Position(_, saved) => Ok(saved),
        Kept::Other(format) => {
            let found = Fields::of(node).and_then(|mut fields| fields.required("format"));
            let position = found.map_or(node.position, |found| found.position);
            Err(in_file(at(
                position,
                format!("`{format}` is not {FORMAT}, the format this loft merges"),
            )))
        }
    }
}

fn in_file(error: super::ReadError) -> FileError {
    FileError {
        file: FILE.to_owned(),
        error,
    }
}

fn fields(node: &Node) -> Read<Kept> {
    let mut fields = Fields::of(node)?;
    let format = fields.text("format")?;
    if format != FORMAT {
        return Ok(Kept::Other(format));
    }
    let branch = fields.text("branch")?;
    let head = fields.text("head")?;
    let base = fields.text("base")?;
    // A commit id is hex, so the plain `null` the file writes for none is told apart by its text.
    let merge_base = fields.optional_text("mergeBase")?.filter(|id| id != "null");
    let at = fields.time("at")?;
    fields.finish()?;
    let position = Position {
        branch,
        head,
        base,
        merge_base,
    };
    Ok(Kept::Position(position, at))
}
