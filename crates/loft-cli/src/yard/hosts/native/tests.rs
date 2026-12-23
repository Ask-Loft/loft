//! How long a post lasts and what it leaves, with no page server and no hook of a client.

use std::path::PathBuf;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use loft_ports::lock;
use serde_json::json;
use yardlog_store::home::Home;

use super::session::{POSTING, Session, folded};
use super::{Kept, within};
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::session::adapter_state::LOCK;

/// How far past its deadline a post may end on a busy machine.
const SLACK: Duration = Duration::from_millis(400);

/// A session with one event that waits, in a directory removed with it.
struct Scratch(Session<Kept>);

impl Scratch {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("hook-post-{}", uuid::Uuid::new_v4()));
        let scratch = Self(Session::at("a-session", Some(dir)));
        scratch.keep(&[1]);
        scratch
    }

    /// Keeps an event of each of `numbers`.
    fn keep(&self, numbers: &[u8]) {
        let events = numbers.iter().map(|n| json!({ "n": n })).collect();
        let kept = |state: &mut Kept| state.keep(events);
        self.0.update(false, after(1000), kept);
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.dir().unwrap().join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.dir().unwrap());
    }
}

fn after(millis: u64) -> Duration {
    within(Duration::from_millis(millis))
}

#[test]
fn a_post_ends_by_its_one_deadline_whichever_lock_another_hook_holds() {
    for busy in [LOCK, POSTING] {
        let scratch = Scratch::new();
        let _held = lock::lock(&scratch.path(busy)).unwrap();
        let until = after(200);
        scratch
            .0
            .post_by(until, |_, _| panic!("nothing can be posted"));
        assert!(after(0) < until + SLACK, "{busy}");
        // One already past waits for nothing.
        let until = after(0);
        scratch
            .0
            .post_by(until, |_, _| panic!("nothing can be posted"));
        assert!(after(0) < until + Duration::from_millis(150), "{busy}");
    }
}

#[test]
fn the_time_spent_on_a_lock_is_taken_from_the_time_the_page_server_has() {
    let scratch = Scratch::new();
    let held = lock::lock(&scratch.path(LOCK)).unwrap();
    let freed = std::thread::spawn(move || {
        crate::yard::clock().wait(Duration::from_millis(300));
        drop(held);
    });
    let until = after(2000);
    let mut given = Vec::new();
    scratch.0.post_by(until, |_, left| {
        given.push(left);
        Some(Untaken::default())
    });
    freed.join().unwrap();
    assert_eq!(given.len(), 1);
    assert!(given[0] < Duration::from_millis(1750), "{given:?}");
}

#[test]
fn a_batch_whose_acceptance_was_never_saved_is_posted_again_unchanged_and_then_let_go() {
    let scratch = Scratch::new();
    let mut posted = Vec::new();
    let mut held = None;
    let until = after(200);
    scratch.0.post_by(until, |batch, _| {
        posted.push(batch.to_vec());
        held = Some(lock::lock(&scratch.path(LOCK)).unwrap());
        Some(Untaken::default())
    });
    assert!(after(0) < until + SLACK);
    drop(held);
    assert_eq!(scratch.0.held().0, posted[0], "it is still in flight");
    scratch.keep(&[2]);
    scratch.0.post_by(after(2000), |batch, _| {
        posted.push(batch.to_vec());
        Some(Untaken::default())
    });
    assert_eq!(posted.len(), 3);
    assert_eq!(posted[1], posted[0]);
    assert_eq!(posted[2][0]["n"], 2);
    assert_eq!(scratch.0.held(), (Vec::new(), Vec::new()));
}

#[test]
fn a_batch_with_no_whole_receipt_is_posted_again_unchanged_before_what_came_since() {
    let home = Home::at(std::env::temp_dir().join("hook-post-no-home"));
    for receipt in [
        None,
        Some(&b""[..]),
        Some(b"{"),
        Some(b"{}"),
        Some(br#"{"recorded":0,"skipped":0,"rejected":[]}"#),
        Some(br#"{"recorded":1,"skipped":0}"#),
        Some(br#"{"recorded":0,"skipped":0,"rejected":[{"index":1}]}"#),
    ] {
        let scratch = Scratch::new();
        let mut posted = Vec::new();
        scratch.0.post_by(after(2000), |batch, _| {
            posted.push(batch.to_vec());
            receipt.and_then(|receipt| receipt::untaken(&home, batch, receipt))
        });
        scratch.keep(&[2]);
        scratch.0.post_by(after(2000), |batch, _| {
            posted.push(batch.to_vec());
            Some(Untaken::default())
        });
        assert_eq!(posted.len(), 3, "{receipt:?}");
        assert_eq!(posted[1], posted[0], "{receipt:?}");
        assert_eq!(posted[2][0]["n"], 2, "{receipt:?}");
        assert_eq!(scratch.0.held(), (Vec::new(), Vec::new()), "{receipt:?}");
    }
}

#[test]
fn what_the_page_server_may_yet_take_is_left_to_the_next_hook_ahead_of_what_came_since() {
    let scratch = Scratch::new();
    scratch.keep(&[2, 3]);
    let mut posted = Vec::new();
    scratch.0.post_by(after(2000), |batch, _| {
        posted.push(batch.to_vec());
        Some(Untaken {
            again: [0, 2].into(),
            never: [1].into(),
        })
    });
    assert_eq!(posted.len(), 1, "one hook posts it once");
    let sent = &posted[0];
    let left = vec![sent[0].clone(), sent[2].clone()];
    assert_eq!(scratch.0.held(), (left, Vec::new()));
}

#[test]
fn no_two_session_ids_have_one_name_on_a_disk_that_takes_capitals_for_small_letters() {
    let longest = ["a".repeat(127), "A".to_owned()].concat();
    let ids = [
        "s2",
        "S2",
        "sessionabc",
        "SessionABC",
        "sessionABC",
        "SESSIONABC",
        "s-2.X",
        &longest,
    ];
    let names = ids.map(|id| folded(id).to_lowercase());
    for (at, name) in names.iter().enumerate() {
        assert!(!names[..at].contains(name), "{name}");
        assert!(name.len() <= 255, "a file system takes it: {name}");
    }
    assert_eq!(folded("s2"), "s2");
}
