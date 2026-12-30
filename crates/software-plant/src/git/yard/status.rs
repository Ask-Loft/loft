//! The status of a worktree, as the git simulator prints it for Yard Client's page server.

use std::fmt::Write as _;

use super::super::INDEX_LOCK;
use super::{Reply, Repository};

/// The branch and path fields of porcelain v2 that Yard reads. Modes and object
/// ids stand in for the contents, which the scenario does not script.
pub(super) fn status(repository: &Repository) -> Reply {
    if repository.yard.stalled_status {
        loop {
            std::thread::park();
        }
    }
    let branch = repository.branch.as_deref().unwrap_or("(detached)");
    let mut out = format!("# branch.head {branch}\0");
    let mut entries = repository.status.iter().collect::<Vec<_>>();
    entries.sort_by_key(|e| (e.code == "??", &e.path));
    for entry in entries {
        let path = &entry.path;
        if entry.code == "??" {
            if !repository.yard.ignored.contains(path) {
                let _ = write!(out, "? {path}\0");
            }
        } else {
            let code = entry.code.replace(' ', ".").replace('R', "A");
            let _ = write!(out, "1 {code} N... 100644 100644 100644 0 0 {path}\0");
            if let Some(from) = &entry.from {
                let _ = write!(out, "1 D. N... 100644 000000 000000 0 0 {from}\0");
            }
        }
    }
    Reply {
        optional_lock: Some(INDEX_LOCK),
        ..Reply::ok(out)
    }
}
