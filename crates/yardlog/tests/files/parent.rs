//! A wave's `parent` in the root (the Feature "Nest a branch under a stage"): the parent's Yard
//! Log and the parent's stage that opened the wave, written only in `yardlog/4` or later. A merge
//! keeps the one that either of two copies names, and that of the earlier opened of two Yard Logs
//! it joins.

use yardlog::codec::ROOT;
use yardlog::log::Parent;
use yardlog::merge::merge_file;
use yardlog::{Format, StageKey, YardLog, YardLogKey};

use super::files;
use crate::common::{at, main_agent, other_session};

fn parent() -> Parent {
    Parent {
        key: YardLogKey::mint(),
        opened_by: StageKey::new(yardlog::Key::mint()),
    }
}

/// `feat/x`'s Yard Log, a wave of `parent`.
fn wave(parent: Option<Parent>) -> YardLog {
    let mut log = YardLog::open("feat/x", "feat/product", at(0), main_agent());
    log.root.parent = parent;
    log
}

#[test]
fn a_wave_s_parent_is_written_after_its_base_and_reads_back() {
    let wave = wave(Some(parent()));
    let root = &files(&wave)[ROOT];
    let parent = wave.root.parent.unwrap();
    let written = format!(
        "base: \"feat/product\"\nparent:\n  key: {}\n  openedBy: {}\n",
        parent.key, parent.opened_by
    );
    assert!(root.contains(&written), "{root}");
    let read = yardlog::codec::read_root(root.as_bytes()).unwrap();
    assert_eq!(read.parent, Some(parent));
}

#[test]
fn a_root_without_a_parent_names_none() {
    let root = &files(&wave(None))[ROOT];
    assert!(!root.contains("parent"), "{root}");
    assert_eq!(
        yardlog::codec::read_root(root.as_bytes()).unwrap().parent,
        None
    );
}

#[test]
fn a_parent_is_written_in_the_fourth_format_or_later() {
    let wave = wave(Some(parent()));
    assert!(wave.root.format >= Format::new(4));
    assert!(files(&wave)[ROOT].starts_with("format: yardlog/4\n"));
}

#[test]
fn a_root_of_an_older_format_that_holds_a_parent_does_not_read() {
    let root = files(&wave(Some(parent())))[ROOT].replacen("yardlog/4", "yardlog/3", 1);
    let error = yardlog::codec::read_root(root.as_bytes()).unwrap_err();
    assert_eq!(error.file, ROOT);
    assert!(error.error.message.contains("parent"), "{error}");
    assert!(error.error.position.is_some(), "{error}");
}

#[test]
fn yard_logs_opened_apart_keep_the_base_and_the_parent_of_the_earlier() {
    let early = wave(Some(parent()));
    let mut late = YardLog::open("feat/x", "develop", at(5), other_session());
    late.root.parent = Some(parent());
    for (ours, theirs) in [(&early, &late), (&late, &early)] {
        let merged = merge_file(
            ROOT,
            None,
            files(ours)[ROOT].as_bytes(),
            files(theirs)[ROOT].as_bytes(),
        )
        .unwrap();
        let root = yardlog::codec::read_root(merged.as_bytes()).unwrap();
        assert_eq!(
            (root.base.as_str(), root.parent),
            ("feat/product", early.root.parent)
        );
    }
}

/// The parent in the merge of the roots of `ours` and `theirs`, over a common base that names none.
fn merged_parent(base: &YardLog, ours: &YardLog, theirs: &YardLog) -> Option<Parent> {
    let root = |log| files(log)[ROOT].clone();
    let merged = merge_file(
        ROOT,
        Some(root(base).as_bytes()),
        root(ours).as_bytes(),
        root(theirs).as_bytes(),
    );
    yardlog::codec::read_root(merged.unwrap().as_bytes())
        .unwrap()
        .parent
}

/// `log`'s copy that names `parent`.
fn naming(log: &YardLog, parent: Parent) -> YardLog {
    let mut copy = log.clone();
    copy.root.parent = Some(parent);
    copy
}

#[test]
fn a_parent_that_one_of_two_copies_names_is_kept_whichever_copy_it_is() {
    let base = wave(None);
    let parent = parent();
    let named = naming(&base, parent);
    assert_eq!(merged_parent(&base, &named, &base), Some(parent));
    assert_eq!(merged_parent(&base, &base, &named), Some(parent));
}

#[test]
fn of_two_copies_that_name_different_parents_this_copy_s_parent_is_kept() {
    let base = wave(None);
    let (one, other) = (parent(), parent());
    let (ours, theirs) = (naming(&base, one), naming(&base, other));
    assert_eq!(merged_parent(&base, &ours, &theirs), Some(one));
    assert_eq!(merged_parent(&base, &theirs, &ours), Some(other));
}
