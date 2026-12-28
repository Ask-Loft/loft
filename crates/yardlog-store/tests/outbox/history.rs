//! What a Yard Log holds to send, read from its folder whenever and wherever it was written: the
//! records its writes put into the outbox in connected mode, with the keys of states made from
//! what the files say, and what is left out with the reason.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use yardlog::Format;
use yardlog::codec::ROOT;
use yardlog::merge::merge_file;
use yardlog::record::keys::{Key, VersionKey};
use yardlog_store::outbox::{LeftOut, Source, Version};
use yardlog_store::session::SessionFile;
use yardlog_store::{History, Past, YardStore, YardStoreError};

use super::{ENDPOINT, outbox};
use crate::common::{Tree, holding, read, snapshot, write, write_with_git};
use crate::position::passport::{close_yard_log, connected};
use crate::position::saved::{HEAD, MERGE_BASE, Standing, scenario};

/// A totals file of `input` tokens.
pub(super) fn totals(input: u32) -> String {
    format!(
        "format: yardtokens/3\nsession: s1\nlastEnded: 2026-10-22T12:00:0{input}Z\n\
         tokens:\n  input: {input}\n"
    )
}

const ACTIVITY: &str = "session: s1\nlastEnded: 2026-10-22T12:00:03Z\ncwd: /Users/ada/shelf\n";

/// What `store` holds to send.
pub(super) fn history(store: &YardStore) -> History {
    match store.history().unwrap() {
        Past::Held(history) => history,
        other => panic!("{other:?}"),
    }
}

fn block(id: &str) -> Source {
    Source::Block(id.to_owned())
}

fn file(name: &str) -> Source {
    Source::File(name.to_owned())
}

/// Whose versions the history of `store` holds, in its order.
fn held(store: &YardStore) -> Vec<Source> {
    let versions = history(store).versions.into_iter();
    versions.map(|version| version.of).collect()
}

/// What the history of `store` leaves out, each with the reason.
fn left_out(store: &YardStore) -> Vec<(Source, String)> {
    let left_out = history(store).left_out.into_iter();
    left_out
        .map(|LeftOut { of, reason }| (of, reason))
        .collect()
}

fn stage_and_note() -> Value {
    json!([
        {"id": "s", "kind": "stage", "title": "S"},
        {"id": "n", "kind": "note", "stage": "s", "markdown": "In /Users/ada/shelf."},
    ])
}

fn note(id: &str, text: &str) -> Value {
    json!([{"id": id, "kind": "note", "stage": "s", "markdown": text}])
}

/// A Yard Log on `feat/x` of a stage and a note, written with no outbox.
fn plain(tree: &Tree) -> YardStore {
    let store = tree.store("feat/x");
    write(&store, &stage_and_note());
    store
}

/// Puts `text` as `session`'s file of `kind` into Yard Log's folder.
fn put_file(store: &YardStore, kind: SessionFile, session: &str, text: &str) {
    let path = store.session_path(kind, session);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A Yard Log written in connected mode from its opening to its close: a stage, three versions of a
/// note, a question sent, both files of a session, `git.yaml` and the close.
fn written_whole(tree: &Tree) -> YardStore {
    let store = connected(tree, "feat/x");
    let standing = Standing::new(store.clone(), &scenario(tree, Some(HEAD), Some(MERGE_BASE)));
    write_with_git(&store, &standing.git, &stage_and_note());
    for input in [1, 2] {
        let file = totals(input);
        let live = store.write_session(SessionFile::Tokens, "s1", file.as_bytes());
        live.unwrap();
        write(&store, &note("n", &format!("Again, {input}.")));
    }
    for kind in [SessionFile::Activity, SessionFile::Consultation] {
        let live = store.write_session(kind, "s1", ACTIVITY.as_bytes());
        live.unwrap();
    }
    let question = json!([{
        "id": "q", "kind": "question", "stage": "s", "prompt": "Which?", "header": "Pick",
        "options": [{"label": "A"}, {"label": "B"}]
    }]);
    write(&store, &question);
    close_yard_log(&store);
    store
}

/// `record` without its version's key `key`.
fn unkeyed(key: &str, record: &str) -> String {
    let named = format!("\"version\":{{\"key\":\"{key}\",");
    assert_eq!(record.matches(&named).count(), 1, "{record}");
    record.replace(&named, "")
}

/// What the state in `record` is of, or none for a block's version, which has a key of its own.
fn state_of(record: &str) -> Option<String> {
    let record: Value = serde_json::from_str(record).unwrap();
    match record["record"].as_str().unwrap() {
        "version" => None,
        "session" => Some(record["kind"].to_string()),
        kind => Some(kind.to_owned()),
    }
}

#[test]
fn the_history_holds_what_its_writes_put_and_a_write_s_key_of_a_state_is_no_smaller() {
    let tree = Tree::new();
    let store = written_whole(&tree);
    let taken = outbox(&tree.scratch, ENDPOINT).take(100, 1 << 20).unwrap();
    // Each entry of a block's version by its key, and the last entry of each state.
    let mut put = BTreeMap::new();
    for entry in taken.entries {
        let of = state_of(&entry.record).unwrap_or_else(|| entry.key.clone());
        put.insert(of, (entry.key, entry.record));
    }
    let found = history(&store);
    assert_eq!(found.left_out, Vec::new());
    for Version { key, record, .. } in &found.versions {
        let key = key.to_string();
        let Some(state) = state_of(record) else {
            assert_eq!(put.remove(&key), Some((key, record.clone())));
            continue;
        };
        let (sent, entry) = put.remove(&state).expect("an entry of the state");
        assert_eq!(unkeyed(&key, record), unkeyed(&sent, &entry));
        assert!(sent >= key, "{state}: {sent} {key}");
    }
    assert_eq!(put, BTreeMap::new(), "each entry has its version");
    let states = [ROOT, "git.yaml", "tokens/s1.yaml", "activity/s1.yaml"].map(file);
    let blocks = ["s", "n", "n", "n", "q"].map(block);
    assert_eq!(held(&store), [&states[..], &blocks].concat());
}

/// Every file under `root` by its path from there.
pub(super) fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = snapshot(root);
    files.retain(|path, _| !path.ends_with('/'));
    files
}

/// Copies the working tree's `.yard/` of `from` into that of `to`.
fn copy(from: &Tree, to: &Tree) {
    for (path, bytes) in files(&from.top().join(".yard")) {
        let path = to.top().join(".yard").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn two_folders_with_the_same_files_give_the_same_versions() {
    let (one, other) = (Tree::new(), Tree::new());
    let store = written_whole(&one);
    copy(&one, &other);
    assert_eq!(history(&store), history(&store));
    // The other's store knows of no outbox.
    assert_eq!(history(&other.store("feat/x")), history(&store));
}

/// Merges the files of Yard Log in `theirs` into those in `ours`, as the merge driver does.
fn merge(base: &BTreeMap<String, Vec<u8>>, ours: &Path, theirs: &Path) {
    for (name, their) in files(theirs) {
        let path = ours.join(&name);
        // What one side alone holds is no conflict: git takes it as it is.
        let Ok(our) = fs::read(&path) else {
            fs::write(path, their).unwrap();
            continue;
        };
        let base = base.get(&name).map(Vec::as_slice);
        let merged = merge_file(&name, base, &our, &their).unwrap();
        fs::write(path, merged).unwrap();
    }
}

#[test]
fn a_copy_a_merge_left_unsettled_gives_every_version_as_written_and_no_file_changes() {
    let (ours, theirs) = (Tree::new(), Tree::new());
    let store = plain(&ours);
    copy(&ours, &theirs);
    let base = files(&store.folder());
    let their_store = theirs.store("feat/x");
    // Both name a note `new`, which a settling would rename.
    write(&store, &note("new", "Ours."));
    write(&their_store, &note("new", "Theirs."));
    let mut brought = history(&their_store).versions;
    brought.retain(|version| version.of == block("new"));
    merge(&base, &store.folder(), &their_store.folder());
    assert!(read(&store).root.unsettled_since.is_some());
    let before = snapshot(&ours.top());
    let found = history(&store);
    assert_eq!(snapshot(&ours.top()), before);
    let keys: Vec<VersionKey> = found.versions.iter().map(|version| version.key).collect();
    for (_, block, version) in read(&store).versions() {
        assert!(keys.contains(&version.key), "{}", block.id);
    }
    assert_eq!(found.versions.len(), 5, "the passport and four versions");
    assert_eq!(brought.len(), 1);
    assert!(found.versions.contains(&brought[0]), "as it was written");
}

#[test]
fn a_closed_yard_log_s_passport_has_a_greater_key_once_a_merge_brought_another_in() {
    let (ours, theirs) = (Tree::new(), Tree::new());
    let store = connected(&ours, "feat/x");
    write(&store, &stage_and_note());
    close_yard_log(&store);
    write(&theirs.store("feat/x"), &stage_and_note());
    // The key a write mints lies anywhere in the second of its Act: here at the end of it.
    let closed = read(&store).root.closed.unwrap();
    let last_of_second = Key::of_parts(closed.at.unix_seconds() * 1000 + 999, 4095, u64::MAX >> 2);
    let sent = VersionKey::new(last_of_second);
    merge(
        &BTreeMap::new(),
        &store.folder(),
        &theirs.store("feat/x").folder(),
    );
    let root = read(&store).root;
    assert_eq!(root.merged.len(), 1);
    let found = history(&store);
    assert_eq!(found.versions[0].of, file(ROOT));
    assert!(found.versions[0].key > sent);
    assert_eq!(history(&store), found, "one state gives one key");
}

#[test]
fn the_folder_s_copy_of_a_session_file_goes_and_not_the_live_one_ahead_of_it() {
    let tree = Tree::new();
    let store = plain(&tree);
    let live = |kind, session, text: &str| {
        store.write_session(kind, session, text.as_bytes()).unwrap();
    };
    live(SessionFile::Tokens, "s1", &totals(1));
    write(&store, &note("n", "Again."));
    live(SessionFile::Tokens, "s1", &totals(2));
    live(SessionFile::Activity, "s2", ACTIVITY);
    let found = history(&store).versions;
    let tokens = found.iter().find(|each| each.of == file("tokens/s1.yaml"));
    let record: Value = serde_json::from_str(&tokens.unwrap().record).unwrap();
    assert_eq!(record["version"]["contents"]["tokens"]["input"], 1);
    assert!(!held(&store).contains(&file("activity/s2.yaml")));
}

#[test]
fn a_session_file_that_does_not_read_is_left_out_with_the_reason_and_the_rest_goes() {
    for (text, why) in [
        ("session: [s1\n", "it does not read: "),
        ("- s1\n", "it does not read: "),
        ("{}\n", "it does not read: "),
        ("session: s1\n", "lastEnded"),
        (
            "format: other/1\nlastEnded: 2026-10-22T12:00:00Z\n",
            "other/1",
        ),
    ] {
        let tree = Tree::new();
        let store = plain(&tree);
        put_file(&store, SessionFile::Tokens, "s1", text);
        put_file(&store, SessionFile::Tokens, "s2", &totals(1));
        let left_out = left_out(&store);
        assert_eq!(left_out.len(), 1, "{text:?}");
        assert_eq!(left_out[0].0, file("tokens/s1.yaml"));
        assert!(left_out[0].1.contains(why), "{left_out:?}");
        let files = [ROOT, "tokens/s2.yaml"].map(file);
        assert_eq!(held(&store), [files, ["s", "n"].map(block)].concat());
    }
}

#[test]
fn a_file_whose_name_is_no_session_s_id_is_left_out_with_the_reason_and_the_rest_goes() {
    let tree = Tree::new();
    let store = plain(&tree);
    for session in ["s1", "s1 2", "codex~s1", "a~b~c"] {
        put_file(&store, SessionFile::Tokens, session, &totals(1));
    }
    let why = "its name is no session's id".to_owned();
    assert_eq!(
        left_out(&store),
        [
            (file("tokens/a~b~c.yaml"), why.clone()),
            (file("tokens/s1 2.yaml"), why)
        ]
    );
    let files = [ROOT, "tokens/codex~s1.yaml", "tokens/s1.yaml"].map(file);
    let blocks = ["s", "n"].map(block);
    assert_eq!(held(&store), [&files[..], &blocks].concat());
}

#[test]
fn a_file_of_another_kind_in_a_session_folder_is_passed_over_without_a_word() {
    let tree = Tree::new();
    let store = plain(&tree);
    put_file(&store, SessionFile::Tokens, "s1", &totals(1));
    put_file(&store, SessionFile::Activity, "s1", ACTIVITY);
    let without = history(&store);
    for name in ["activity/.DS_Store", "tokens/s1.yaml.bak"] {
        fs::write(store.folder().join(name), totals(2)).unwrap();
    }
    assert_eq!(history(&store), without);
}

#[test]
fn a_session_file_that_cannot_be_read_at_all_is_left_out_by_its_name() {
    let tree = Tree::new();
    let store = plain(&tree);
    // A directory stands where a file goes, and a file where the folder of the totals files does.
    fs::create_dir_all(store.session_path(SessionFile::Activity, "s1")).unwrap();
    fs::write(store.folder().join("tokens"), "").unwrap();
    let of: Vec<Source> = left_out(&store).into_iter().map(|(of, _)| of).collect();
    assert_eq!(of, ["tokens", "activity/s1.yaml"].map(file));
    assert_eq!(held(&store), [file(ROOT), block("s"), block("n")]);
}

#[test]
fn a_totals_file_of_a_newer_format_goes_as_it_stands() {
    let tree = Tree::new();
    let store = plain(&tree);
    let newer = totals(1).replace("yardtokens/3", "yardtokens/9");
    put_file(&store, SessionFile::Tokens, "s1", &newer);
    let found = history(&store);
    assert_eq!(found.left_out, Vec::new());
    let version = &found.versions[1];
    assert!(version.record.contains("yardtokens/9"), "{version:?}");
    assert_eq!(version.key.to_string()[14..18], *"7009");
}

#[test]
fn a_git_yaml_that_does_not_read_is_left_out_with_the_reason_and_the_rest_goes() {
    let tree = Tree::new();
    let store = plain(&tree);
    fs::write(store.folder().join("git.yaml"), "format: yardgit/2\n").unwrap();
    let left_out = left_out(&store);
    assert_eq!(left_out.len(), 1);
    assert_eq!(left_out[0].0, file("git.yaml"));
    assert!(left_out[0].1.contains("yardgit/2"), "{left_out:?}");
    assert_eq!(held(&store), [file(ROOT), block("s"), block("n")]);
}

#[test]
fn a_version_too_large_for_a_batch_is_left_out_by_its_block_s_id_and_the_rest_goes() {
    let tree = Tree::new();
    let store = plain(&tree);
    write(&store, &note("large", &"x".repeat(1024 * 1024)));
    let large = (block("large"), "larger than a batch carries".to_owned());
    assert_eq!(left_out(&store), [large]);
    assert_eq!(held(&store), [file(ROOT), block("s"), block("n")]);
}

#[test]
fn a_yard_log_of_a_newer_format_is_told_apart_from_none_and_from_one_that_does_not_read() {
    let tree = Tree::new();
    assert_eq!(tree.store("feat/x").history().unwrap(), Past::Absent);
    let store = plain(&tree);
    let root = store.folder().join(ROOT);
    let text = fs::read_to_string(&root).unwrap();
    let current = Format::CURRENT.to_string();
    fs::write(&root, text.replacen(&current, "yardlog/99", 1)).unwrap();
    let past = store.history().unwrap();
    assert!(matches!(past, Past::Newer(_)), "{past:?}");
    fs::write(&root, "format: [\n").unwrap();
    let error = store.history().unwrap_err();
    assert!(
        matches!(error, YardStoreError::Unreadable { .. }),
        "{error}"
    );
}

#[test]
fn the_history_waits_until_another_process_lets_go_of_yard_log_s_lock() {
    let tree = Tree::new();
    let store = plain(&tree);
    let expected = store.history().unwrap();
    let mut holder = holding(&store.lock_path(), &tree.scratch.0.join("held"));
    let (send, given) = channel();
    let reading = thread::spawn(move || send.send(store.history()).unwrap());
    // A machine too slow to read by then hides a history that does not wait, and fails no other.
    let early = given.recv_timeout(Duration::from_millis(500));
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(early.is_err(), "it is read while the lock is held");
    let history = given.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(history.unwrap(), expected);
    reading.join().unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_put_into_the_folder_while_the_history_waits_for_the_lock_is_named_and_not_read() {
    let tree = Tree::new();
    let store = plain(&tree);
    let link = store.folder().join("tokens");
    let held = loft_ports::lock::lock(&store.lock_path()).unwrap();
    let reading = thread::spawn(move || store.history());
    // A machine too slow to wait for the lock by then finds the link before it, and fails nothing.
    thread::sleep(Duration::from_millis(500));
    std::os::unix::fs::symlink(&tree.scratch.0, link).unwrap();
    drop(held);
    let past = reading.join().unwrap().unwrap();
    assert_eq!(past, Past::Linked("tokens".to_owned()));
}
