//! Worker ownership and session heartbeats answer different questions.
use super::Report;
use crate::yard::{now, page::sessions, session::codex_files};
use loft_ports::lock;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use yardlog::actor::identity::SessionKey;
use yardlog_store::home::{Home, HomeFile};

pub(super) fn inspect(report: &mut Report, home: &Home, mut roots: BTreeSet<PathBuf>) {
    roots.insert(home.dir().join("codex"));
    let selected = codex_files::session_dir("");
    let mut incomplete = selected.is_err();
    roots.extend(selected);
    let mut held = 0;
    for root in roots {
        let (count, partial) = count(&root);
        held += count;
        incomplete |= partial;
    }
    if incomplete {
        report.unknown("worker-locations");
    }
    match held {
        0 if incomplete => report.unknown("codex-workers"),
        0 => report.note(
            "codex-workers",
            "idle",
            "No held worker lock in the selected home or known plugin directories. Other PLUGIN_DATA locations may be unavailable.",
        ),
        n => report.note(
            "codex-workers",
            "running",
            format!("{n} held worker locks across the selected home and known plugin directories."),
        ),
    }
    let bytes = home.read(HomeFile::Sessions);
    let records = match bytes {
        Ok(None) => Some(BTreeMap::new()),
        Ok(Some(bytes)) => {
            serde_json::from_slice::<BTreeMap<String, serde_json::Value>>(&bytes).ok()
        }
        Err(_) => None,
    };
    for (host, check) in [
        ("codex", "codex-heartbeats"),
        ("claude-code", "claude-heartbeats"),
    ] {
        let (Some(records), Ok(at)) = (records.as_ref(), now()) else {
            report.unknown(check);
            continue;
        };
        let mut recent = 0;
        let mut stale = 0;
        let mut unknown = 0;
        for (key, value) in records {
            if SessionKey::parse(key).host() != host {
                continue;
            }
            match value.as_str().and_then(|s| s.parse().ok()) {
                None => unknown += 1,
                Some(t) if sessions::stopped(Some(t), at) => stale += 1,
                Some(_) => recent += 1,
            }
        }
        let status = if recent > 0 {
            "recent"
        } else if stale > 0 {
            "stale"
        } else if unknown > 0 {
            "unknown"
        } else {
            "idle"
        };
        report.note(
            check,
            status,
            format!("{recent} recent, {stale} stale, {unknown} unreadable."),
        );
    }
}

fn count(root: &Path) -> (usize, bool) {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) => return (0, e.kind() != ErrorKind::NotFound),
    };
    let mut held = 0;
    let mut partial = false;
    for entry in entries {
        let result = entry.ok().and_then(|entry| {
            if !entry.file_type().ok()?.is_dir() {
                return Some(false);
            }
            lock::is_held(&entry.path().join("worker.lock")).ok()
        });
        match result {
            Some(true) => held += 1,
            Some(false) => {}
            None => partial = true,
        }
    }
    (held, partial)
}
