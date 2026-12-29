//! The trees the page server serves, kept in `~/.yard/trees.json` so that a page server started
//! later serves them again; and what the page lists of them: each repository, by the top of its
//! main worktree, each of its trees served, and each branch's Yard Log under the tree's `.yard/`,
//! the tree's current branch's first and those carried from another branch after it, offered
//! only to read. Above the list come the open submissions of every current branch's Yard Log.
//! What the list says of a Yard Log is kept with the stamps of its root file, which each write to
//! the Yard Log rewrites, and of its labels file, which a publish writes, and read again only once
//! either stamp moves; whether a session of it runs (`running`), and whether the base branch of an
//! Assembly holds its Yard Log, are read at each listing.

pub mod inherited;
mod running;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use yardlog::assembly::standing::standing;
use yardlog::assembly::titles;
use yardlog::codec::ROOT;
use yardlog::codec::labels::LABELS;
use yardlog::log::{Block, Root, Submission};
use yardlog::record::body::Body;
use yardlog::record::keys::YardLogKey;
use yardlog::{Time, YardLog, query};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::session::branches;
use yardlog_store::{Held, Place, YARD, YardStore};

use super::watch::{FileStamp, stamp_of};
use crate::yard::args::Beyond;
use crate::yard::branch::Branch;
use crate::yard::failure::Failure;
use crate::yard::page::render::{act, actor};
use crate::yard::page::sessions::Heard;
use crate::yard::page::{self, served};
use inherited::{Inherited, distinct, distinct_count, page};
use running::Writers;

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

/// What the list says of one Yard Log, as its files alone give it.
#[derive(Clone, Default)]
struct Summary {
    /// Its entry.
    fields: Value,
    /// The open submissions it adds.
    waits: Vec<Value>,
    /// Who wrote it, where it was read.
    writers: Option<Writers>,
    /// Of an Assembly not closed, or closed before its merge was recorded, its base branch and its
    /// key, and what its entry says of it once that branch holds its Yard Log, which only git
    /// knows.
    shipped: Option<(String, YardLogKey, Value)>,
}

impl Summary {
    /// Its entry and the open submissions it adds, as they read at `now`: an Assembly whose base
    /// branch `holds` its Yard Log is shipped and waits for nothing; and a session that wrote it
    /// runs or has stopped, as `heard` says.
    fn at(
        mut self,
        holds: impl Fn(&str, YardLogKey) -> bool,
        heard: &Heard,
        now: Time,
    ) -> (Value, Vec<Value>) {
        if let Some((base, key, shipped)) = self.shipped
            && holds(&base, key)
        {
            self.fields["assembly"] = shipped;
            self.fields["waiting"] = json!(0);
            self.waits.clear();
        }
        if let Some(writers) = self.writers {
            writers.say(&mut self.fields, heard, now);
        }
        (self.fields, self.waits)
    }
}

/// What the list said of one Yard Log, as it was when its root file and its labels file, where it
/// had one, had `stamp`, read as inherited or not.
struct Entry {
    stamp: (FileStamp, Option<FileStamp>),
    inherited: bool,
    summary: Summary,
}

/// What the page server last read of each Yard Log for the list, by its tree and its branch.
#[derive(Default)]
pub struct Entries(Mutex<HashMap<(PathBuf, String), Entry>>);

impl Entries {
    /// What is kept, whichever thread held it last, as a thread that panicked left it.
    fn kept(&self) -> MutexGuard<'_, HashMap<(PathBuf, String), Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the list says of `branch`'s Yard Log in `place`'s tree: what is kept while its root
    /// file and its labels file keep their stamps, or what `read` reads again. One that could not
    /// be read is not kept, so that the next list tries again.
    fn summary(
        &self,
        place: &Place,
        branch: &str,
        inherited: bool,
        read: impl FnOnce() -> Summary,
    ) -> Summary {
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
            return entry.summary.clone();
        }
        drop(kept);
        let summary = read();
        kept = self.kept();
        match stamp {
            Some(stamp) if summary.fields.get("error").is_none() => {
                let entry = Entry {
                    stamp,
                    inherited,
                    summary: summary.clone(),
                };
                kept.insert(key, entry);
            }
            _ => {
                kept.remove(&key);
            }
        }
        summary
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
    let heard = Heard::read(home);
    let now = crate::yard::now()?;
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
            let kept = entries.summary(&place, &branch, inherited, || {
                summary(&place, &branch, inherited, port, &repository)
            });
            let holds = |base: &str, key| {
                Branch::at(YardGit::default(), place.on(&branch), Beyond { port })
                    .and_then(|on| on.base_holds(base, key))
                    .unwrap_or(false)
            };
            let (summary, added) = kept.at(holds, &heard, now);
            // A Yard Log that could not be read has no key: its tree and branch stand for it.
            let key = summary["key"].as_str().map_or_else(
                || format!("{}\n{branch}", place.tree.display()),
                str::to_owned,
            );
            seen.insert((place.tree.clone(), branch));
            waits.extend(added);
            if summary.get("assembly").is_some() {
                // An Assembly is listed with its tree, whichever branch the tree is on.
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
fn summary(place: &Place, branch: &str, inherited: bool, port: u16, repository: &str) -> Summary {
    let fields = json!({
        "branch": branch,
        "inherited": inherited,
        "url": page::url(port, &place.tree, branch),
        "waiting": 0,
    });
    let mut summary = Summary {
        fields,
        ..Summary::default()
    };
    read(&mut summary, place, branch, inherited, port, repository);
    summary
}

/// Reads into `summary` what `branch`'s Yard Log in the tree gives.
fn read(
    summary: &mut Summary,
    place: &Place,
    branch: &str,
    inherited: bool,
    port: u16,
    repository: &str,
) {
    let fields = &mut summary.fields;
    // Only the root is read of Yard Log that cannot wait on the person: inherited or closed.
    let read = store_of(place, branch).and_then(|store| Ok((store.read_root()?, store)));
    let (root, store) = match read {
        Ok((Some(Ok(root)), store)) => (root, store),
        Ok((Some(Err(format)), _)) => {
            fields["format"] = json!(format.to_string());
            fields["newer"] = json!(true);
            return;
        }
        Ok((None, _)) => return,
        Err(failure) => {
            fields["error"] = failure_value(failure);
            return;
        }
    };
    say_root(fields, &root);
    summary.writers = Some(Writers::of(&root));
    let assembly = root.assembly.is_some();
    if !assembly && (inherited || root.closed.is_some()) {
        return;
    }
    let log = match store.read() {
        Ok(Held::Log(log)) => log,
        Ok(_) => return,
        Err(error) => {
            fields["error"] = failure_value(error.into());
            return;
        }
    };
    summary.writers = Some(Writers::of_log(&log));
    // A labels file that does not read gives no label, as before a publish wrote one.
    let label = store.labels().ok().flatten().map(|labels| labels.label);
    let entry = |on_base| {
        let mut entry = assembly_entry(&log, on_base)?;
        if let Some(label) = &label {
            entry["label"] = json!(label.to_string());
        }
        Some(entry)
    };
    if let Some(entry) = entry(false) {
        fields["assembly"] = entry;
    }
    if yardlog::write::ship::may_be_merged(&log) {
        summary.shipped = entry(true).map(|entry| (root.base.clone(), root.key, entry));
    }
    if inherited || root.closed.is_some() {
        return;
    }
    let mut count = 0;
    for (submission, blocks) in open(&log) {
        count += blocks.len();
        let asked: Vec<Value> = blocks.iter().map(|block| asking(block)).collect();
        let ids: Vec<&str> = blocks.iter().map(|block| block.id.as_str()).collect();
        let sender = query::sender(submission);
        let mut wait = json!({
            "asked": asked,
            "repository": repository,
            "tree": place.tree.display().to_string(),
            "main": is_main(place),
            "branch": branch,
            "url": page::url(port, &place.tree, branch),
            "submission": submission.key.to_string(),
            "sent": act(query::sending(submission)),
            "sentReached": crate::yard::page::render_log::sent_reached(submission),
            "agent": actor(sender),
            "blocks": ids,
        });
        let launch = sender.agent().and_then(|agent| log.lineage.delegate(agent));
        if let Some(delegate) = launch {
            wait["delegate"] = delegate.json();
        }
        summary.waits.push(wait);
    }
    fields["waiting"] = json!(count);
}

/// Says in `fields` what `root` alone gives of its Yard Log.
fn say_root(fields: &mut Value, root: &Root) {
    fields["key"] = json!(root.key.to_string());
    fields["title"] = json!(root.title);
    fields["revision"] = json!(root.revision);
    fields["format"] = json!(root.format.to_string());
    fields["closed"] = json!(root.closed.is_some());
    fields["openedAt"] = json!(root.opened.at.to_string());
    if let Some(closed) = &root.closed {
        fields["closedAt"] = json!(closed.at.to_string());
    }
}

/// What the list says of the Assembly whose Yard Log is `log`: its name, the short form of its
/// key, when it started, and where it stands, with what paused it while it is paused. `on_base`
/// says whether its base branch holds its Yard Log.
fn assembly_entry(log: &YardLog, on_base: bool) -> Option<Value> {
    let standing = standing(log, on_base)?;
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
    });
    if let Some((_, station)) = standing.station.and_then(|id| assembly.line.station(id)) {
        entry["station"] = json!(station.id.as_str());
        entry["stationTitle"] = json!(titles::of_station(station));
    }
    if let Some(pause) = assembly.open_pause() {
        entry["pausedBy"] = json!(pause.cause.as_str());
        entry["since"] = json!(pause.since.unwrap_or(pause.deed.act.at).to_string());
    }
    Some(entry)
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
