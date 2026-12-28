//! The person's comment on a block that waits on them (the Feature "Comment on a block that
//! waits"): a record of its own, kept with its block, that leaves the block waiting, and refused
//! once the block no longer waits.

use serde_json::json;
use yardlog::actor::act::{Actor, Channel};
use yardlog::query::{self, State};
use yardlog::write::Context;
use yardlog::write::respond::{self, Commented, Refused};
use yardlog::{SubmissionKey, YardLog};

use crate::common::{answer, at, context, handle, main_agent, person, planned, question, write};
use crate::merge::merged;

fn sent(log: &mut YardLog, ids: &[&str], seconds: u64) -> SubmissionKey {
    let batch: Vec<serde_json::Value> = ids.iter().map(|id| question(id)).collect();
    let context = Context {
        send: true,
        ..context(&main_agent(), seconds)
    };
    write(log, &json!(batch), &context).submission.unwrap()
}

fn comment(log: &mut YardLog, id: &str, text: &str, seconds: u64) -> Result<Commented, Refused> {
    let block = log.find(&handle(id)).unwrap().key;
    respond::comment(log, block, text, &person(Channel::Page, seconds))
}

#[test]
fn a_comment_is_a_record_of_its_own_with_a_minted_key_the_person_and_the_channel_page() {
    let mut log = planned();
    sent(&mut log, &["q1"], 2);
    let commented = comment(&mut log, "q1", "Why not both?", 3).unwrap();
    let block = log.find(&handle("q1")).unwrap();
    let [kept] = &block.comments[..] else {
        panic!("{:?}", block.comments);
    };
    assert_eq!(kept.key, commented.key);
    assert_ne!(kept.key.key(), block.key.key());
    assert_eq!(kept.key.key().version(), 7);
    assert_eq!(kept.text, "Why not both?");
    assert_eq!(kept.channel, Channel::Page);
    assert_eq!(
        kept.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned()
        }
    );
    assert_eq!(kept.act.at, at(3));
}

#[test]
fn commenting_raises_the_revision_by_one_and_leaves_the_block_waiting_and_its_submission_open() {
    let mut log = planned();
    let key = sent(&mut log, &["q1"], 2);
    let before = log.root.revision;
    let commented = comment(&mut log, "q1", "Why?", 3).unwrap();
    assert_eq!(commented.revision, before + 1);
    assert_eq!(log.root.revision, before + 1);
    let block = log.find(&handle("q1")).unwrap();
    assert!(query::counted(&log, block).is_none());
    assert!(query::waits(&log, block));
    let submission = log.submission(key).unwrap();
    assert_eq!(query::state_of(&log, submission), State::Open);
}

#[test]
fn a_block_takes_more_than_one_comment_each_kept_in_the_order_it_was_sent() {
    let mut log = planned();
    sent(&mut log, &["q1"], 2);
    comment(&mut log, "q1", "First.", 3).unwrap();
    comment(&mut log, "q1", "Second.", 4).unwrap();
    let block = log.find(&handle("q1")).unwrap();
    let texts: Vec<&str> = (block.ordered_comments().into_iter())
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(texts, ["First.", "Second."]);
}

#[test]
fn a_comment_on_a_block_that_no_longer_waits_is_refused_saying_what_became_of_it_and_records_nothing()
 {
    let mut log = planned();
    let withdrawn = sent(&mut log, &["q1"], 2);
    sent(&mut log, &["q2"], 3);
    answer(&mut log, "q2", "A", &person(Channel::Terminal, 4));
    respond::withdraw(&mut log, withdrawn, main_agent(), at(5)).unwrap();
    let before = log.clone();
    for (id, became) in [
        ("q2", "it was answered in the terminal first"),
        ("q1", "its submission was withdrawn"),
    ] {
        let refused = comment(&mut log, id, "Why?", 6).unwrap_err();
        let message = refused.to_string();
        assert!(message.contains(id), "{message}");
        assert!(message.contains(became), "{message}");
        assert_eq!(log, before, "a refused comment changed Yard Log");
    }
}

#[test]
fn a_comment_of_blanks_alone_is_refused_and_records_nothing() {
    let mut log = planned();
    sent(&mut log, &["q1"], 2);
    let before = log.clone();
    let refused = comment(&mut log, "q1", " \n\t ", 3).unwrap_err();
    assert!(matches!(refused, Refused::Invalid { .. }), "{refused}");
    assert_eq!(log, before);
}

#[test]
fn a_comment_is_kept_unchanged_when_a_merge_joins_two_copies_that_hold_it() {
    let mut base = planned();
    sent(&mut base, &["q1"], 2);
    comment(&mut base, "q1", "Kept as written.", 3).unwrap();
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    comment(&mut ours, "q1", "Ours.", 4).unwrap();
    comment(&mut theirs, "q1", "Theirs.", 5).unwrap();
    let result = merged(Some(&base), &ours, &theirs);
    let block = result.find(&handle("q1")).unwrap();
    let texts: Vec<&str> = (block.ordered_comments().into_iter())
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(texts, ["Kept as written.", "Ours.", "Theirs."]);
    let first = &base.find(&handle("q1")).unwrap().comments[0];
    assert!(block.comments.contains(first), "the comment was rewritten");
}
