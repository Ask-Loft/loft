//! An outbox found when a write needs it: the store asks once for each write, for the worktree
//! whose Yard Log it holds and before it takes Yard Log's lock, and never for a read.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use loft_ports::lock;
use serde_json::json;
use yardlog_store::YardStore;
use yardlog_store::home::Home;
use yardlog_store::outbox::Outbox;
use yardlog_store::session::SessionFile;

use super::{ENDPOINT, entries};
use crate::common::{Tree, read, write};

/// A totals file of session `s1`.
const TOTALS: &[u8] = b"format: yardtokens/2\nsession: s1\ntokens:\n  input: 1\n";

thread_local! {
    /// Each worktree an outbox was looked up for, in order.
    static ASKED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// The outbox beside the worktree `tree`, noting that it was asked for.
fn beside(tree: &Path) -> Option<Outbox> {
    ASKED.with_borrow_mut(|asked| asked.push(tree.to_owned()));
    let home = tree.parent()?.join(".yard");
    Some(Home::at(home).outbox(ENDPOINT))
}

/// [`beside`], where the lock of `feat/x`'s Yard Log is free; no outbox where it is taken.
fn beside_unlocked(tree: &Path) -> Option<Outbox> {
    let lock = tree.join(".git/yard/feat%2Fx.lock");
    assert!(lock.is_file(), "{}", lock.display());
    let _free = lock::try_lock(&lock).unwrap()?;
    beside(tree)
}

/// The worktrees asked for since the last call.
fn asked() -> Vec<PathBuf> {
    ASKED.with_borrow_mut(std::mem::take)
}

/// `feat/x`'s Yard Log, open, finding its outbox through `found`.
fn finding(tree: &Tree, found: fn(&Path) -> Option<Outbox>) -> YardStore {
    let store = tree.store("feat/x");
    write(&store, &json!([]));
    store.finding_outbox(found)
}

#[test]
fn a_write_asks_once_for_the_outbox_of_its_worktree_and_copies_into_it() {
    let tree = Tree::new();
    let store = finding(&tree, beside);
    let stage = json!([{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]);
    write(&store, &stage);
    assert_eq!(asked(), [tree.top()]);
    assert_eq!(entries(&tree.scratch).len(), 1);
}

#[test]
fn a_rewrite_of_a_session_file_asks_once_for_the_outbox_and_copies_into_it() {
    let tree = Tree::new();
    let store = finding(&tree, beside);
    let unsent = store.rewrite_session(SessionFile::Tokens, "s1", TOTALS);
    assert_eq!(unsent.unwrap(), None);
    assert_eq!(asked(), [tree.top()]);
    assert_eq!(entries(&tree.scratch).len(), 1);
}

#[test]
fn a_read_asks_for_no_outbox() {
    let tree = Tree::new();
    let store = finding(&tree, beside);
    read(&store);
    store.read_root().unwrap();
    store.read_partial().unwrap();
    let _ = store.session_files(SessionFile::Tokens);
    assert_eq!(asked(), Vec::<PathBuf>::new());
}

#[test]
fn the_outbox_is_asked_for_before_yard_log_s_lock_is_taken() {
    let tree = Tree::new();
    let store = finding(&tree, beside_unlocked);
    write(&store, &json!([]));
    store
        .rewrite_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    assert_eq!(asked().len(), 2);
}
