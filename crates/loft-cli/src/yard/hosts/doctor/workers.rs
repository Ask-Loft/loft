//! Worker ownership and session heartbeats answer different questions.
use super::Report;
use crate::yard::{now, page::sessions, session::codex_files};
use loft_ports::lock;
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use yardlog::actor::identity::SessionKey;
use yardlog_store::home::{Home, HomeFile};

pub(super) fn inspect(report: &mut Report, home: &Home) {
    match count() {
        Some(0) => report.note(
            "codex-workers",
            "idle",
            "No held worker lock. This alone cannot tell whether a hook ran.",
        ),
        Some(n) => report.note(
            "codex-workers",
            "running",
            format!("{n} held worker locks."),
        ),
        None => report.unknown("codex-workers"),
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

fn count() -> Option<usize> {
    let root = codex_files::session_dir("").ok()?;
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Some(0),
        Err(_) => return None,
    };
    let mut held = 0;
    for entry in entries {
        let entry = entry.ok()?;
        if entry.file_type().ok()?.is_dir()
            && lock::is_held(&entry.path().join("worker.lock")).ok()?
        {
            held += 1;
        }
    }
    Some(held)
}
