//! What Yard Client keeps of each Assembly that ships (the Feature "Size the work"): the record of
//! its reach and of what it took, kept in its home for the repository it shipped in, since a
//! repository that ignores `.yard/` holds no shipped Assembly on its base branch; and the shipped
//! Assemblies of a repository that history sizes later work by.

use std::collections::BTreeSet;

use yardlog::assembly::is_shipped;
use yardlog::assembly::sizing::shipped::{Shipped, shipped};
use yardlog::session::totals::TotalsFormat;
use yardlog::session::usage::Counts;
use yardlog_store::home::Home;
use yardlog_store::session::{SessionFile, branches};
use yardlog_store::{Held, Place, YardStore};

use crate::yard::failure::Failure;
use crate::yard::session::session_files;

/// Keeps in the home the record of the Assembly whose Yard Log `store` holds, as it is now, for
/// the repository it shipped in: none where it is not shipped with a recorded merge, or the home
/// cannot be reached. A record already kept is left as it is. A failure to keep it fails nothing,
/// since what shipped the Assembly is recorded already.
pub fn keep(store: &YardStore) {
    let (Some(home), Ok(Held::Log(log))) = (Home::from_env(), store.read()) else {
        return;
    };
    if let Some(record) = shipped(&log, tokens(store)) {
        home.keep_shipped(store.common_dir(), &record).ok();
    }
}

/// The tokens the sessions' totals files of the Yard Log `store` holds count, as the page sums
/// them for its head: a totals file of a format this `loft` does not read counts none.
fn tokens(store: &YardStore) -> Counts {
    let known = (session_files::read(store, SessionFile::Tokens).into_iter())
        .filter(|file| TotalsFormat::of(file).is_some_and(TotalsFormat::is_known));
    known.fold(Counts::default(), |mut sum, file| {
        sum.add(Counts::from_fields(&file["tokens"]));
        sum
    })
}

/// The shipped Assemblies of the repository the worktree `place` lies in: those the home keeps a
/// record of for the repository, then those whose Yard Logs the tree's `.yard/` holds as shipped
/// with a recorded merge, each Assembly once. A Yard Log that does not read is passed over.
pub fn known(place: &Place) -> Result<Vec<Shipped>, Failure> {
    let mut known = match Home::from_env() {
        Some(home) => home.shipped(&place.common_dir)?,
        None => Vec::new(),
    };
    let mut keys: BTreeSet<_> = known.iter().map(|record| record.key).collect();
    for branch in branches(&place.tree)? {
        let Some(record) = in_tree(place, &branch) else {
            continue;
        };
        if keys.insert(record.key) {
            known.push(record);
        }
    }
    Ok(known)
}

/// What the Assembly whose Yard Log the tree `place` holds for `branch` took, where it shipped
/// with a recorded merge; its root is read first, so that only such a Yard Log is read whole.
fn in_tree(place: &Place, branch: &str) -> Option<Shipped> {
    let store = YardStore::new(place.on(branch)).ok()?;
    let Ok(Some(Ok(root))) = store.read_root() else {
        return None;
    };
    let assembly = root.assembly.as_deref()?;
    if !is_shipped(assembly, false) {
        return None;
    }
    let Ok(Held::Log(log)) = store.read() else {
        return None;
    };
    shipped(&log, tokens(&store))
}
