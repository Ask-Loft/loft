//! The person's comments on a block, kept with the block in its stage's file: written after its
//! versions and answers, read back, and refused in Yard Log older than `yardlog/5`.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::actor::act::Channel;
use yardlog::codec::{ROOT, stage_file};
use yardlog::write::Context;
use yardlog::write::respond;

use super::{files, read};
use crate::assembly::files::refused;
use crate::common::{context, handle, main_agent, person, planned, question, write};

/// The files of Yard Log whose question `q1` waits with a comment, the name of its stage's file,
/// the block's key and the comment's.
fn commented() -> (BTreeMap<String, String>, String, String, String) {
    let mut log = planned();
    let context = Context {
        send: true,
        ..context(&main_agent(), 2)
    };
    write(&mut log, &json!([question("q1")]), &context);
    let block = log.find(&handle("q1")).unwrap().key;
    let made = respond::comment(&mut log, block, "Why not both?", &person(Channel::Page, 3));
    let comment = made.unwrap().key;
    let (file, _) = log.block(block).unwrap();
    let name = stage_file(file.stage.key.stage());
    (files(&log), name, block.to_string(), comment.to_string())
}

#[test]
fn a_comment_is_kept_under_its_block_in_the_stage_s_file_and_reads_back() {
    let (written, name, block, comment) = commented();
    let text = &written[&name];
    let own = text.find(&format!("- key: {block}")).unwrap();
    let held = text
        .find(&format!("    comments:\n      - key: {comment}\n"))
        .unwrap();
    assert!(own < held, "{text}");
    assert!(text[held..].contains("channel: page"), "{text}");
    assert!(text[held..].contains("text: \"Why not both?\""), "{text}");
    let read = read(&written).unwrap();
    let block = read.find(&handle("q1")).unwrap();
    assert_eq!(block.comments.len(), 1);
    assert_eq!(block.comments[0].key.to_string(), comment);
    assert_eq!(block.comments[0].text, "Why not both?");
}

#[test]
fn a_comment_in_yard_log_of_the_fourth_format_is_refused_at_its_line() {
    let (mut written, name, _, comment) = commented();
    let root = written[ROOT].replacen("format: yardlog/5", "format: yardlog/4", 1);
    written.insert(ROOT.to_owned(), root);
    let line = written[&name]
        .lines()
        .position(|line| line.trim_start() == format!("- key: {comment}"))
        .unwrap();
    let (file, at, message) = refused(&written);
    assert_eq!((file, at), (name, Some(line + 1)), "{message}");
    assert!(message.contains("`comments`"), "{message}");
    assert!(message.contains("yardlog/4"), "{message}");
}
