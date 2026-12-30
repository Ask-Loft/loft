//! When the files a worktree changed were last modified, as `git status` lists them: what the page
//! server compares a task's calls against to find the edits a shell call made.

use std::path::{Component, Path};

use super::YardGit;

impl YardGit {
    /// The last modification times in Unix seconds of changed and untracked files.
    /// No path, content or previous state is needed by the page server.
    ///
    /// # Errors
    ///
    /// The worktree changed branches, the status failed or git exceeded its time budget.
    pub fn modified(&self, tree: &Path, branch: &str) -> std::io::Result<Vec<u64>> {
        use std::io::{Error, ErrorKind};
        use std::time::{Duration, UNIX_EPOCH};

        let call = [
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-ahead-behind",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ];
        let bytes = self.git.bounded(tree, &call, Duration::from_secs(2))?;
        let records = bytes.split(|&byte| byte == 0);
        let head = format!("# branch.head {branch}");
        if !records.clone().any(|line| line == head.as_bytes()) {
            return Err(Error::other("worktree changed branches"));
        }
        let mut times = Vec::new();
        for line in records {
            let Some(name) = status_path(line) else {
                continue;
            };
            let path = Path::new(name);
            if path.starts_with(".yard")
                || path.starts_with(".git")
                || !path.components().all(|c| matches!(c, Component::Normal(_)))
            {
                continue;
            }
            let meta = match tree.join(path).symlink_metadata() {
                Ok(meta) if !meta.is_dir() => meta,
                Ok(_) => continue,
                // A deleted child can have a file where its parent used to be.
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            };
            if let Ok(elapsed) = meta.modified()?.duration_since(UNIX_EPOCH) {
                times.push(elapsed.as_secs());
            }
        }
        Ok(times)
    }
}

/// With renames off, the path follows one, eight or ten space-separated fields.
/// A removed file has no timestamp, even if a directory now stands in its place.
fn status_path(line: &[u8]) -> Option<&std::ffi::OsStr> {
    let fields = match line.first()? {
        b'?' => 1,
        b'1' => 8,
        b'u' => 10,
        _ => return None,
    };
    let path = line.splitn(fields + 1, |&byte| byte == b' ').nth(fields)?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        Some(std::ffi::OsStr::from_bytes(path))
    }
    #[cfg(not(unix))]
    std::str::from_utf8(path).ok().map(std::ffi::OsStr::new)
}

#[cfg(all(test, unix))]
#[test]
fn status_paths_keep_even_non_utf8_names() {
    use std::os::unix::ffi::OsStrExt as _;
    let path = Path::new(status_path(b"? name-\xff").unwrap());
    assert_eq!(path.as_os_str().as_bytes(), b"name-\xff");
}
