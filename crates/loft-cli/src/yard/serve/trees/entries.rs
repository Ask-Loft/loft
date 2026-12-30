//! What the list says of each Yard Log, kept from one listing to the next: what its files alone give
//! is kept with the stamps of its root file, which each write to the Yard Log rewrites, and of its
//! labels file, which a publish writes, and read again only once either stamp moves.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::codec::ROOT;
use yardlog::codec::labels::LABELS;
use yardlog::record::keys::YardLogKey;
use yardlog_store::{Place, YARD};

use super::merges::{Listing, Merges};
use super::running::Writers;
use crate::yard::page::sessions::Heard;
use crate::yard::serve::watch::{FileStamp, stamp_of};

/// What the list says of one Yard Log, as its files alone give it.
#[derive(Clone, Default)]
pub struct Summary {
    /// Its entry.
    pub fields: Value,
    /// The open submissions it adds.
    pub waits: Vec<Value>,
    /// Who wrote it, where it was read.
    pub writers: Option<Writers>,
    /// Of an Assembly not closed, or closed before its merge was recorded, its base branch and its
    /// key, and what its entry says of it once that branch holds its Yard Log, which only git
    /// knows.
    pub shipped: Option<(String, YardLogKey, Value)>,
}

impl Summary {
    /// Its entry and the open submissions it adds, as they read at `now`: an Assembly whose base
    /// branch `holds` its Yard Log is shipped and waits for nothing; and a session that wrote it
    /// runs or has stopped, as `heard` says.
    pub fn at(
        mut self,
        holds: impl FnOnce(&str, YardLogKey) -> bool,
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

/// What the page server last learned for the list.
#[derive(Default)]
pub struct Entries {
    /// What it read of each Yard Log, by its tree and its branch.
    read: Mutex<HashMap<(PathBuf, String), Entry>>,
    /// Whether each Assembly's base branch holds its Yard Log, as git told it.
    merges: Merges,
}

impl Entries {
    /// One listing's questions of git, before the first.
    pub fn merges(&self) -> Listing<'_> {
        self.merges.listing()
    }

    /// What is kept, whichever thread held it last, as a thread that panicked left it.
    fn kept(&self) -> MutexGuard<'_, HashMap<(PathBuf, String), Entry>> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the list says of `branch`'s Yard Log in `place`'s tree: what is kept while its root
    /// file and its labels file keep their stamps, or what `read` reads again. One that could not
    /// be read is not kept, so that the next list tries again.
    pub fn summary(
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
    pub fn keep_only(&self, seen: &HashSet<(PathBuf, String)>) {
        let mut kept = self.kept();
        kept.retain(|key, _| seen.contains(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_server_forgets_what_it_read_of_a_yard_log_no_tree_holds_any_more() {
        let entries = Entries::default();
        let key = |tree: &str, branch: &str| (PathBuf::from(tree), branch.to_owned());
        for (tree, branch) in [("/work/a", "main"), ("/work/a", "old"), ("/work/b", "main")] {
            let entry = Entry {
                stamp: ((1, None), None),
                inherited: false,
                summary: Summary::default(),
            };
            entries.kept().insert(key(tree, branch), entry);
        }
        entries.keep_only(&HashSet::from([key("/work/a", "main")]));
        let kept: Vec<_> = entries.kept().keys().cloned().collect();
        assert_eq!(kept, [key("/work/a", "main")]);
    }
}
