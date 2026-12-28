//! `loft yard backfill` follows no symbolic link below `.yard/`: a repository can carry one that
//! leads to the Yard Log of another repository on the machine. What one leads to is left out and
//! named, and where `.yard` itself is one, the command puts nothing.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::{Value, json};

use super::taken_back::{FOREIGN, put_dead};
use super::{ADDRESS, backfill, said, written, written_on};
use crate::common::yard::{BRANCH, Yard};
use crate::yard::connected::flush::outcomes::dead;
use crate::yard::connected::mode::{connected, entries, keys, outbox};

/// Each branch `done`, the result of a backfill, left out whole, with the reason.
fn left_whole(done: &Value) -> Vec<(&str, &str)> {
    let left_out = done["leftOut"].as_array().unwrap().iter();
    left_out
        .map(|left| {
            assert_eq!(left.as_object().unwrap().len(), 2, "{left}");
            let text = |name: &str| left[name].as_str().unwrap();
            (text("branch"), text("reason"))
        })
        .collect()
}

/// The name of the file at `path`.
fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn what_a_link_that_stands_for_a_branch_s_folder_leads_to_is_left_out_and_the_link_named() {
    let (yard, private) = (written(), written());
    let below = yard.scratch.0.join(".yard");
    symlink(private.scratch.0.join(".yard"), below.join("x")).unwrap();
    symlink(private.folder(BRANCH), below.join("feat/private")).unwrap();
    symlink(".", below.join("a")).unwrap();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!(
        (code, &done["yardLogs"], &done["put"]),
        (Some(0), &json!(1), &json!(5))
    );
    let why = "it is a symbolic link, which is not followed";
    assert_eq!(
        left_whole(&done),
        [("a", why), ("feat/private", why), ("x", why)]
    );
    assert_eq!(entries(&yard).len(), 5);
    let line = format!("Left out of x: {why}");
    assert!(said(&yard).contains(&line));
}

#[test]
fn a_yard_log_whose_folder_holds_a_link_at_any_depth_is_left_out_whole_and_the_others_put() {
    let private = written();
    let mut yard = written();
    let linked = ["feat/deep", "feat/root", "feat/stage", "feat/tokens"];
    for branch in linked {
        written_on(&mut yard, branch);
    }
    let theirs = private.folder(BRANCH);
    let folder = |branch: &str| yard.folder(branch);
    let deep = folder("feat/deep").join("one/two");
    fs::create_dir_all(&deep).unwrap();
    symlink("nowhere", deep.join("three")).unwrap();
    let root = folder("feat/root").join("yardlog.yaml");
    fs::remove_file(&root).unwrap();
    symlink(theirs.join("yardlog.yaml"), &root).unwrap();
    let stage = fs::read_dir(folder("feat/stage"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| !["yardlog.yaml", "git.yaml"].contains(&name(path).as_str()))
        .unwrap();
    let moved = yard.scratch.home().join("stage.yaml");
    fs::rename(&stage, &moved).unwrap();
    symlink(&moved, &stage).unwrap();
    symlink(&theirs, folder("feat/tokens").join("tokens")).unwrap();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!(
        (code, &done["yardLogs"], &done["put"]),
        (Some(0), &json!(1), &json!(5))
    );
    let links = ["one/two/three", "yardlog.yaml", &name(&stage), "tokens"];
    let left = left_whole(&done);
    assert_eq!(left.len(), linked.len(), "{left:?}");
    for ((left, branch), link) in left.into_iter().zip(linked).zip(links) {
        let why = format!("it holds a symbolic link, `{link}`, and none is followed");
        assert_eq!(left, (branch, why.as_str()));
    }
}

#[test]
fn a_link_in_the_folder_of_one_branch_leaves_the_yard_log_of_a_branch_below_it_to_be_put() {
    let mut yard = Yard::new();
    for branch in ["fix", "fix/login"] {
        written_on(&mut yard, branch);
    }
    let link = |branch: &str| yard.folder(branch).join("link");
    symlink("nowhere", link("fix")).unwrap();
    let left = |yard: &Yard| {
        let (_, done) = backfill(yard, &connected(ADDRESS));
        let left = left_whole(&done).into_iter().map(|(branch, _)| branch);
        left.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(left(&yard), ["fix"]);
    fs::rename(link("fix"), link("fix/login")).unwrap();
    assert_eq!(left(&yard), ["fix/login"]);
}

#[test]
fn where_yard_s_own_folder_is_a_link_a_backfill_puts_nothing_takes_nothing_back_and_says_so() {
    let (yard, private) = (Yard::new(), written());
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    let refused = dead(&yard);
    symlink(
        private.scratch.0.join(".yard"),
        yard.scratch.0.join(".yard"),
    )
    .unwrap();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &done["outcome"]), (Some(1), &json!("error")));
    let message = done["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`.yard`"), "{message}");
    assert!(message.contains("is a symbolic link"), "{message}");
    assert_eq!(keys(&yard), Vec::<String>::new());
    assert_eq!(dead(&yard), refused);
    let lock = outbox(&yard).with_file_name("flush.lock");
    assert!(!lock.exists(), "it ends before it takes the flush's lock");
}
