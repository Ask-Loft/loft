//! The commits the branch's head reaches since a commit, as git's log prints them, oldest first,
//! each with the lines it changed in each file: what a cycle of an Assembly records when it ends.

use yardlog::Time;
use yardlog::record::assembly::{Commit, FileChange};

/// git's log of the commits a range gives, oldest first, each as a NUL-ended line of
/// `commit`, its id, its time in seconds, its author's name and email and its subject, separated
/// by tabs, followed, where it changed a file, by a newline and the lines it added and removed
/// and the path of each file, NUL-ended; completed by the range. No setting of git's log changes
/// the answer: `--root` gives the files of the first commit whatever `log.showRoot` says, and
/// `--no-show-signature` keeps the check of a signature out of the lines.
pub const COMMITS: [&str; 8] = [
    "log",
    "--reverse",
    "--root",
    "--no-show-signature",
    "--no-renames",
    "--numstat",
    "-z",
    "--format=commit%x09%H%x09%at%x09%an%x09%ae%x09%s",
];

/// The start of each commit's line, which no line of changes starts with.
const HEADER: &str = "commit\t";

/// The commits git's log printed, or the part it could not read.
pub(crate) fn read(printed: &[u8]) -> Result<Vec<Commit>, String> {
    let printed = String::from_utf8_lossy(printed);
    let mut commits: Vec<Commit> = Vec::new();
    for part in printed.split('\0').filter(|part| !part.is_empty()) {
        if let Some(header) = part.strip_prefix(HEADER) {
            commits.push(commit(header).ok_or_else(|| part.to_owned())?);
            continue;
        }
        let change = file(part.trim_start_matches('\n')).ok_or_else(|| part.to_owned())?;
        commits
            .last_mut()
            .ok_or_else(|| part.to_owned())?
            .files
            .push(change);
    }
    Ok(commits)
}

fn commit(header: &str) -> Option<Commit> {
    let mut fields = header.splitn(5, '\t');
    let hash = fields.next()?.to_owned();
    let at = Time::from_unix_seconds(fields.next()?.parse().ok()?).ok()?;
    let name = fields.next()?;
    let email = fields.next()?;
    let subject = fields.next()?.to_owned();
    Some(Commit {
        hash,
        subject,
        author: format!("{name} <{email}>"),
        at,
        files: Vec::new(),
    })
}

/// The lines a commit changed in one file; a binary file's, which git counts as `-`, as none.
fn file(line: &str) -> Option<FileChange> {
    let mut fields = line.splitn(3, '\t');
    let count = |field: &str| match field {
        "-" => Some(0),
        lines => lines.parse().ok(),
    };
    let added = count(fields.next()?)?;
    let removed = count(fields.next()?)?;
    Some(FileChange {
        path: fields.next()?.to_owned(),
        added,
        removed,
    })
}
