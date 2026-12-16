//! The paths a branch changed since its merge base with the base branch: those its commits
//! changed, those the working tree changes and no commit holds yet, and new files git does not
//! ignore, each from the repository's top directory, a renamed file by both of its paths.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use loft_ports::git::{BaseRefusal, Git, TOP_LEVEL, base_commit, first_line, records, succeeded};

/// What one git call in `dir` printed, or a refusal for a git that cannot run or fails, or a
/// directory outside any repository.
fn call(git: &Git, dir: &Path, args: &[&str]) -> Result<Vec<u8>, BaseRefusal> {
    Ok(succeeded(args, git.run(dir, args)?)?)
}

/// The repository's top directory, from `dir`.
///
/// # Errors
///
/// `dir` lies outside any repository, or git fails.
pub fn top_level(git: &Git, dir: &Path) -> Result<PathBuf, BaseRefusal> {
    Ok(PathBuf::from(first_line(&call(git, dir, &TOP_LEVEL)?)))
}

/// The paths the branch at `root` changed since its merge base with `base`, sorted.
///
/// # Errors
///
/// The merge base cannot be read, or git fails.
pub fn changed_paths(git: &Git, root: &Path, base: &str) -> Result<BTreeSet<String>, BaseRefusal> {
    let commit = base_commit(git, root, base)?;
    let committed = call(
        git,
        root,
        &["diff", "--name-only", "--no-renames", "-z", &commit, "HEAD"],
    )?;
    let status = call(
        git,
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let mut paths: BTreeSet<String> = records(&committed).collect();
    paths.extend(status_paths(&status));
    Ok(paths)
}

/// The paths of porcelain v1 `-z` status records: each entry's path, and a rename's or a copy's
/// original path, which follows it as a record of its own.
fn status_paths(stdout: &[u8]) -> Vec<String> {
    let mut paths = Vec::new();
    let mut records = records(stdout);
    while let Some(record) = records.next() {
        let Some((code, path)) = record.split_at_checked(3) else {
            continue;
        };
        paths.push(path.to_owned());
        if code.contains(['R', 'C']) {
            paths.extend(records.next());
        }
    }
    paths
}
