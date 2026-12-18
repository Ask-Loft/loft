//! A wave's `parent` in the root (the Feature "Nest a branch under a stage"): the parent's Yard
//! Log and the parent's stage that opened the wave, written only in `yardlog/3` or later, and kept
//! from the earlier opened of two Yard Logs a merge joins.

use std::collections::BTreeMap;

use yardlog::codec::ROOT;
use yardlog::log::Parent;
use yardlog::merge::merge_file;
use yardlog::{Format, StageKey, YardLog, YardLogKey};

use crate::common::{at, main_agent, other_session};

fn parent() -> Parent {
    Parent {
        key: YardLogKey::mint(),
        opened_by: StageKey::new(yardlog::Key::mint()),
    }
}

/// `feat/x`'s Yard Log, a wave of `parent`, opened at `seconds`.
fn wave(parent: Option<Parent>, seconds: u64) -> YardLog {
    let mut log = YardLog::open("feat/x", "feat/product", at(seconds), main_agent());
    log.root.parent = parent;
    log
}

fn files(log: &YardLog) -> BTreeMap<String, String> {
    log.files().into_iter().collect()
}

#[test]
fn a_wave_s_parent_is_written_after_its_base_and_reads_back() {
    let wave = wave(Some(parent()), 0);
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
    let root = &files(&wave(None, 0))[ROOT];
    assert!(!root.contains("parent"), "{root}");
    assert_eq!(
        yardlog::codec::read_root(root.as_bytes()).unwrap().parent,
        None
    );
}

#[test]
fn a_parent_is_written_in_the_third_format_or_later() {
    let wave = wave(Some(parent()), 0);
    assert!(wave.root.format >= Format::new(3));
    assert!(files(&wave)[ROOT].starts_with("format: yardlog/3\n"));
}

#[test]
fn a_root_of_an_older_format_that_holds_a_parent_does_not_read() {
    let root = files(&wave(Some(parent()), 0))[ROOT].replacen("yardlog/3", "yardlog/2", 1);
    let error = yardlog::codec::read_root(root.as_bytes()).unwrap_err();
    assert_eq!(error.file, ROOT);
    assert!(error.error.message.contains("parent"), "{error}");
    assert!(error.error.position.is_some(), "{error}");
}

#[test]
fn yard_logs_opened_apart_keep_the_base_and_the_parent_of_the_earlier() {
    let early = wave(Some(parent()), 0);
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
