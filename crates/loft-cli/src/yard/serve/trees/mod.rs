//! The trees the page server serves, kept in `~/.yard/trees.json` so that a page server started
//! later serves them again; and what the page lists of them: each repository, by the top of its
//! main worktree, each of its trees served, and each branch's Yard Log under the tree's `.yard/`,
//! the tree's current branch's first and those carried from another branch after it, offered
//! only to read. Above the list come the open submissions of every current branch's Yard Log.
//! What the list says of a Yard Log is kept with the stamps of its root file, which each write to
//! the Yard Log rewrites, and of its labels file, which a publish writes, and read again only once
//! either stamp moves.

pub mod inherited;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use yardlog::actor::identity::session_key;
use yardlog::assembly::standing::{Standing, State, standing};
use yardlog::codec::ROOT;
use yardlog::codec::labels::LABELS;
use yardlog::log::{Block, Submission};
use yardlog::record::body::Body;
use yardlog::{Time, YardLog, query};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::session::branches;
use yardlog_store::{Held, Place, YARD, YardStore};

use super::watch::{FileStamp, stamp_of};
use crate::yard::failure::Failure;
use crate::yard::page::render::{act, actor};
use crate::yard::page::{self, served, sessions};
use inherited::{Inherited, distinct, distinct_count, page};

/// The repository a worktree belongs to, named by the top of its main worktree.
pub fn repository(place: &Place) -> String {
    let common = &place.common_dir;
    let top = if common.file_name().is_some_and(|name| name == ".git") {
        common.parent().unwrap_or(common)
    } else {
        common
    };
    top.display().to_string()
}

/// Whether the worktree is its repository's main worktree: its own git directory, which holds
/// `yard`, is the repository's common directory.
fn is_main(place: &Place) -> bool {
    place.git_yard.parent() == Some(place.common_dir.as_path())
}

/// The store of `branch`'s Yard Log in the worktree `place` names, whatever branch it is on.
pub fn store_of(place: &Place, branch: &str) -> Result<YardStore, Failure> {
    Ok(YardStore::new(place.on(branch))?)
}

/// Each open submission of `log`, with its blocks that wait on the person: those not yet
/// answered or decided.
fn open(log: &YardLog) -> Vec<(&Submission, Vec<&Block>)> {
    query::open_submissions(log)
        .into_iter()
        .filter_map(|key| log.submission(key))
        .map(|submission| {
            let blocks = submission
                .blocks
                .iter()
                .filter_map(|key| log.block(*key))
                .map(|(_, block)| block)
                .filter(|block| query::counted(log, block).is_none())
                .collect();
            (submission, blocks)
        })
        .collect()
}

/// What the list said of one Yard Log: its entry and the open submissions it added, as they were
/// when its root file and its labels file, where it had one, had `stamp`, read as inherited or
/// not.
struct Entry {
    stamp: (FileStamp, Option<FileStamp>),
    inherited: bool,
    summary: Value,
    waits: Vec<Value>,
}

/// What the page server last read of each Yard Log for the list, by its tree and its branch.
#[derive(Default)]
pub struct Entries(Mutex<HashMap<(PathBuf, String), Entry>>);

impl Entries {
    /// What is kept, whichever thread held it last, as a thread that panicked left it.
    fn kept(&self) -> MutexGuard<'_, HashMap<(PathBuf, String), Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The entry of `branch`'s Yard Log in `place`'s tree and the open submissions it adds: the
    /// one kept while its root file and its labels file keep their stamps, or read again. One
    /// that could not be read is not kept, so that the next list tries again.
    fn entry(
        &self,
        place: &Place,
        branch: &str,
        inherited: bool,
        read: impl FnOnce() -> (Value, Vec<Value>),
    ) -> (Value, Vec<Value>) {
        let key = (place.tree.clone(), branch.to_owned());
        let folder = place.tree.join(YARD).join(branch);
        let stamp_at = |name| {
            fs::metadata(folder.join(name))
                .ok()
                .map(|meta| stamp_of(&meta))
        };
        let stamp = stamp_at(ROOT).map(|root| (root, stamp_at(LABELS)));
        let mut kept = self.kept();
        if let (Some(stamp), Some(entry)) = (stamp, kept.get(&key))
            && entry.stamp == stamp
            && entry.inherited == inherited
        {
            return (entry.summary.clone(), entry.waits.clone());
        }
        drop(kept);
        let (summary, waits) = read();
        kept = self.kept();
        match stamp {
            Some(stamp) if summary.get("error").is_none() => {
                let entry = Entry {
                    stamp,
                    inherited,
                    summary: summary.clone(),
                    waits: waits.clone(),
                };
                kept.insert(key, entry);
            }
            _ => {
                kept.remove(&key);
            }
        }
        (summary, waits)
    }

    /// Forgets what was read of each Yard Log that `seen` does not name.
    fn keep_only(&self, seen: &HashSet<(PathBuf, String)>) {
        let mut kept = self.kept();
        kept.retain(|key, _| seen.contains(key));
    }
}

/// What the trees served hold of one repository: each tree with its current branch's Yard Log,
/// every inherited Yard Log each of them holds, and the keys of the Yard Logs its trees are on.
#[derive(Default)]
struct Holdings {
    trees: Vec<Value>,
    inherited: Vec<Inherited>,
    current: HashSet<String>,
}

/// What every tree served holds, by repository, and the open submissions of the current
/// branches' Yard Logs.
type Gathered = (BTreeMap<String, Holdings>, Vec<Value>);

/// What `Gathered` holds, as the trees served give it now.
fn gather(home: &Home, port: u16, entries: &Entries) -> Result<Gathered, Failure> {
    let git = YardGit::default();
    let mut repositories: BTreeMap<String, Holdings> = BTreeMap::new();
    let mut waits = Vec::new();
    let mut seen = HashSet::new();
    for tree in served::trees(home)? {
        let Ok(place) = Place::locate(&git, &tree) else {
            continue;
        };
        let repository = repository(&place);
        let held = repositories.entry(repository.clone()).or_default();
        let mut logs = Vec::new();
        let mut assemblies = Vec::new();
        for branch in branches(&place.tree)? {
            let inherited = place.branch.as_deref() != Some(branch.as_str());
            let (summary, added) = entries.entry(&place, &branch, inherited, || {
                summary(&place, &branch, inherited, port, &repository)
            });
            // A Yard Log that could not be read has no key: its tree and branch stand for it.
            let key = summary["key"].as_str().map_or_else(
                || format!("{}\n{branch}", place.tree.display()),
                str::to_owned,
            );
            seen.insert((place.tree.clone(), branch));
            waits.extend(added);
            if summary.get("assembly").is_some() {
                // An Assembly is listed with its tree, whichever branch the tree is on.
                let mut summary = summary;
                heard(&mut summary["assembly"], home);
                assemblies.push(summary);
            } else if inherited {
                let mut entry = summary;
                entry["tree"] = json!(place.tree.display().to_string());
                let main = is_main(&place);
                held.inherited.push(Inherited { key, main, entry });
            } else {
                held.current.insert(key);
                logs.push(summary);
            }
        }
        assemblies.sort_by_cached_key(|entry| {
            let started = entry["assembly"]["startedAt"].as_str().unwrap_or_default();
            std::cmp::Reverse((started.to_owned(), entry["key"].to_string()))
        });
        held.trees.push(json!({
            "tree": place.tree.display().to_string(),
            "main": is_main(&place),
            "branch": place.branch,
            "assemblies": assemblies,
            "logs": logs,
        }));
    }
    entries.keep_only(&seen);
    Ok((repositories, waits))
}

/// What the page lists of every tree served: by repository, then by tree with its current
/// branch's Yard Log, and the count of the repository's inherited Yard Logs; and above them, the
/// open submissions of each current branch's Yard Log, oldest first.
pub fn listing(home: &Home, port: u16, entries: &Entries) -> Result<Value, Failure> {
    let (repositories, mut waits) = gather(home, port, entries)?;
    order_waiting(&mut waits);
    let count: usize = waits
        .iter()
        .map(|wait| wait["blocks"].as_array().map_or(0, Vec::len))
        .sum();
    let repositories: Vec<Value> = repositories
        .into_iter()
        .map(|(repository, held)| {
            let inherited = distinct_count(&held.inherited, &held.current);
            json!({ "repository": repository, "trees": held.trees, "inherited": inherited })
        })
        .collect();
    Ok(json!({ "repositories": repositories, "waiting": waits, "count": count }))
}

fn order_waiting(waits: &mut [Value]) {
    // Revisions are local to one log: group equal-time ties by log before comparing them.
    waits.sort_by_cached_key(|wait| {
        let text = |field| wait[field].as_str().unwrap_or_default().to_owned();
        (
            wait["sent"]["at"].as_str().unwrap_or_default().to_owned(),
            text("tree"),
            text("branch"),
            wait["sentReached"]
                .as_u64()
                .or_else(|| wait["sent"]["revision"].as_u64())
                .unwrap_or(0),
            text("submission"),
        )
    });
}

/// The page from `from` of `repository`'s inherited Yard Logs whose branch or title holds
/// `filter`, with how many there are.
pub fn inherited(
    home: &Home,
    port: u16,
    entries: &Entries,
    repository: &str,
    filter: &str,
    from: usize,
) -> Result<Value, Failure> {
    let (mut repositories, _) = gather(home, port, entries)?;
    let held = repositories.remove(repository).unwrap_or_default();
    let mut page = page(&distinct(held.inherited, &held.current), filter, from);
    page["repository"] = json!(repository);
    Ok(page)
}

/// What the page lists of `branch`'s Yard Log in the tree: its title, its revision, whether it
/// is closed, inherited or of a newer format, and how many of its blocks wait on the person;
/// and the open submissions of a current branch's Yard Log.
fn summary(
    place: &Place,
    branch: &str,
    inherited: bool,
    port: u16,
    repository: &str,
) -> (Value, Vec<Value>) {
    let mut waits = Vec::new();
    let fields = fields(place, branch, inherited, port, repository, &mut waits);
    (fields, waits)
}

/// The fields of `summary`'s entry, its open submissions added to `waits`.
fn fields(
    place: &Place,
    branch: &str,
    inherited: bool,
    port: u16,
    repository: &str,
    waits: &mut Vec<Value>,
) -> Value {
    let mut fields = json!({
        "branch": branch,
        "inherited": inherited,
        "url": page::url(port, &place.tree, branch),
        "waiting": 0,
    });
    // Only the root is read of Yard Log that cannot wait on the person: inherited or closed.
    let read = store_of(place, branch).and_then(|store| Ok((store.read_root()?, store)));
    let (root, store) = match read {
        Ok((Some(Ok(root)), store)) => (root, store),
        Ok((Some(Err(format)), _)) => {
            fields["format"] = json!(format.to_string());
            fields["newer"] = json!(true);
            return fields;
        }
        Ok((None, _)) => return fields,
        Err(failure) => {
            fields["error"] = failure_value(failure);
            return fields;
        }
    };
    fields["key"] = json!(root.key.to_string());
    fields["title"] = json!(root.title);
    fields["revision"] = json!(root.revision);
    fields["format"] = json!(root.format.to_string());
    fields["closed"] = json!(root.closed.is_some());
    fields["openedAt"] = json!(root.opened.at.to_string());
    if let Some(closed) = &root.closed {
        fields["closedAt"] = json!(closed.at.to_string());
    }
    let assembly = root.assembly.is_some();
    if !assembly && (inherited || root.closed.is_some()) {
        return fields;
    }
    let log = match store.read() {
        Ok(Held::Log(log)) => log,
        Ok(_) => return fields,
        Err(error) => {
            fields["error"] = failure_value(error.into());
            return fields;
        }
    };
    if let Some(mut entry) = assembly_entry(&log) {
        // A labels file that does not read gives no label, as before a publish wrote one.
        if let Ok(Some(labels)) = store.labels() {
            entry["label"] = json!(labels.label.to_string());
        }
        fields["assembly"] = entry;
    }
    if inherited || root.closed.is_some() {
        return fields;
    }
    let mut count = 0;
    for (submission, blocks) in open(&log) {
        count += blocks.len();
        let asked: Vec<Value> = blocks.iter().map(|block| asking(block)).collect();
        let ids: Vec<&str> = blocks.iter().map(|block| block.id.as_str()).collect();
        waits.push(json!({
            "asked": asked,
            "repository": repository,
            "tree": place.tree.display().to_string(),
            "main": is_main(place),
            "branch": branch,
            "url": page::url(port, &place.tree, branch),
            "submission": submission.key.to_string(),
            "sent": act(query::sending(submission)),
            "sentReached": crate::yard::page::render_log::sent_reached(submission),
            "agent": actor(query::sender(submission)),
            "blocks": ids,
        }));
    }
    fields["waiting"] = json!(count);
    fields
}

/// What the list says of the Assembly whose Yard Log is `log`: its name, the short form of its
/// key, when it started, and where it stands, with what paused it while it is paused. It is kept
/// until the root changes, with the sessions of its agents, by which [`heard`] reads at each
/// listing whether they all went unheard.
fn assembly_entry(log: &YardLog) -> Option<Value> {
    let standing = standing(log, false)?;
    let agents: Vec<String> = (standing.sessions.iter())
        .map(|agent| session_key(&agent.host, &agent.session))
        .collect();
    let assembly = standing.assembly;
    let started = assembly
        .cycles
        .first()
        .map_or(&log.root.opened, |cycle| &cycle.act);
    let mut entry = json!({
        "short": log.root.key.short(),
        "name": assembly.name,
        "state": standing.state.as_str(),
        "waiting": standing.waiting,
        "startedAt": started.at.to_string(),
        "sessions": agents,
        "acted": standing.acted.map(|at| at.to_string()),
    });
    if let Some((_, station)) = standing.station.and_then(|id| assembly.line.station(id)) {
        entry["station"] = json!(station.id.as_str());
        entry["stationTitle"] = json!(station.title);
    }
    if let Some(pause) = assembly.open_pause() {
        entry["pausedBy"] = json!(pause.cause.as_str());
    }
    Some(entry)
}

/// The Assembly of the list `entry` as it reads now: paused by an interruption, since the last of
/// its agents was heard or changed it, where it is at work and all of them went unheard; with the
/// sessions and the last change it was kept with taken out.
fn heard(entry: &mut Value, home: &Home) {
    let Some(fields) = entry.as_object_mut() else {
        return;
    };
    let agents = fields.remove("sessions").unwrap_or_default();
    let acted: Option<Time> =
        (fields.remove("acted")).and_then(|at| at.as_str().and_then(|text| text.parse().ok()));
    let Ok(now) = crate::yard::now() else {
        return;
    };
    if entry["state"] != State::AtWork.as_str() {
        return;
    }
    let sessions = sessions::Heard::read(home);
    let heard: Vec<Option<Time>> = (agents.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .map(|key| sessions.of(key))
        .collect();
    if let Some(since) = Standing::interruption(&heard, acted, now) {
        entry["state"] = json!(State::Paused.as_str());
        entry["pausedBy"] = json!("interruption");
        entry["since"] = json!(since.to_string());
    }
}

/// What `block` asks the person: its id, its kind, and its question's prompt or its approval's
/// or plan's title.
fn asking(block: &Block) -> Value {
    let text = match &block.current().body {
        Body::Question(question) => question.prompt.clone(),
        Body::Approval(approval) => approval.title.clone(),
        Body::Plan(plan) => plan.title.clone(),
        _ => String::new(),
    };
    json!({ "id": block.id.as_str(), "kind": block.kind.as_str(), "text": text })
}

/// The errors a failure gives, for a listing that goes on past it.
pub fn failure_value(failure: Failure) -> Value {
    match failure {
        Failure::Stopped(stop) => json!(stop.errors),
        Failure::Refused { errors, .. } | Failure::Partial { errors, .. } => json!(errors),
        Failure::Usage(message) => json!([crate::json::error("usage", &message, &[])]),
    }
}

#[cfg(test)]
mod tests;
