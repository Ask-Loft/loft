//! The version that a task's version written again repeats, in its stage's file: written, read
//! back, and refused where it can name none.

use std::collections::BTreeMap;

use yardlog::YardLog;
use yardlog::codec::{ROOT, stage_file};

use crate::assembly::cycles::planned;
use crate::assembly::files::refused;
use crate::assembly::{into_build_again, read_back};
use crate::common::handle;

/// An Assembly in its second cycle of Build, into which its task `work` was written again.
fn written_again() -> YardLog {
    let mut log = planned();
    into_build_again(&mut log);
    log
}

/// The files of [`written_again`], the name of the file of the stage `build`, and the place in its
/// lines of the one `repeats` it holds.
fn repeating() -> (BTreeMap<String, String>, String, usize) {
    let log = written_again();
    let files: BTreeMap<String, String> = log.files().into_iter().collect();
    let build = stage_file(log.find(&handle("build")).unwrap().key.stage());
    let held = |line: &str| line.trim_start().starts_with("repeats: ");
    let at = files[&build].lines().position(held).unwrap();
    (files, build, at)
}

/// Puts `put`, each line indented as the line they replace, at `at` in the file `name` of `files`.
fn put(files: &mut BTreeMap<String, String>, name: &str, at: usize, put: &[&str]) {
    let mut lines: Vec<String> = files[name].lines().map(str::to_owned).collect();
    let indent = " ".repeat(lines[at].len() - lines[at].trim_start().len());
    lines.splice(at..=at, put.iter().map(|line| format!("{indent}{line}")));
    files.insert(name.to_owned(), format!("{}\n", lines.join("\n")));
}

#[test]
fn the_version_written_again_records_the_version_it_repeats_and_reads_back_with_it() {
    let log = written_again();
    let versions = log.find(&handle("work")).unwrap().ordered();
    let [first, again] = versions[..] else {
        panic!("{versions:?}");
    };
    assert_eq!((first.repeats, again.repeats), (None, Some(first.key)));
    let (files, build, at) = repeating();
    let line = files[&build].lines().nth(at).unwrap();
    assert!(line.trim_start().starts_with("repeats: "), "{line}");
    assert_eq!(read_back(&log), log);
}

#[test]
fn a_repeats_that_names_no_other_version_of_its_task_is_refused_at_its_line() {
    let (files, build, at) = repeating();
    // The version's own key stands before its Act, its cycle and the version it repeats.
    let own = files[&build].lines().take(at).collect::<Vec<_>>();
    let own = own.iter().rev().find_map(|line| line.split_once("- key: "));
    let own = own.unwrap().1.to_owned();
    for key in ["01a1646f-0000-7000-8000-000000000000".to_owned(), own] {
        let mut files = files.clone();
        put(&mut files, &build, at, &[&format!("repeats: {key}")]);
        let (file, line, message) = refused(&files);
        assert_eq!((file, line), (build.clone(), Some(at + 1)), "{message}");
        assert!(message.contains(&key), "{message}");
    }
}

#[test]
fn a_repeats_on_a_version_of_a_block_other_than_a_task_is_refused_at_its_line() {
    let (mut files, build, at) = repeating();
    let repeats = files[&build].lines().nth(at).unwrap().trim().to_owned();
    // The stage's own versions come first in its file, the Act's time next after the key.
    let time = files[&build]
        .lines()
        .position(|line| line.trim_start().starts_with("at: "))
        .unwrap();
    let act = files[&build].lines().nth(time).unwrap().trim().to_owned();
    put(&mut files, &build, time, &[&repeats, &act]);
    let (file, line, message) = refused(&files);
    assert_eq!((file, line), (build, Some(time + 1)), "{message}");
    assert!(message.contains("`repeats`"), "{message}");
}

#[test]
fn a_repeats_in_yard_log_of_the_third_format_is_refused_at_its_line() {
    let (mut files, build, at) = repeating();
    let root = files[ROOT].replacen("format: yardlog/5", "format: yardlog/3", 1);
    files.insert(ROOT.to_owned(), root);
    // Without the cycles, which the third format does not hold either.
    let cycle = |line: &&str| line.trim_start().starts_with("cycle: ");
    let above = files[&build].lines().take(at).filter(cycle).count();
    let kept: Vec<&str> = files[&build].lines().filter(|line| !cycle(line)).collect();
    let text = format!("{}\n", kept.join("\n"));
    files.insert(build.clone(), text);
    let (file, line, message) = refused(&files);
    assert_eq!((file, line), (build, Some(at + 1 - above)), "{message}");
    assert!(message.contains("`repeats`"), "{message}");
    assert!(message.contains("yardlog/3"), "{message}");
}
