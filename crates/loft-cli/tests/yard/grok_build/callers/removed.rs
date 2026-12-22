//! The end of a turn of the Agents Window whose only workspace root was removed since the
//! conversation started there: it settles the turn, and an interruption the work, of the conversation
//! whose start recorded that very root, and of no other.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::native::{Client, Tool, merged};
use super::super::{CODE, WINDOW, context, kept, open, queued, refused, reply, told, window, with};
use super::lifetime::step;
use super::recorded::{taken, works};
use crate::common::Scratch;
use crate::common::yard::Yard;

const CLIENT: Client = Client::Window;

/// A conversation of the Agents Window at its first turn, in a workspace of its own, with an active
/// task in the Yard Log of `yard`, which lies elsewhere and stays.
struct Conversation {
    yard: Yard,
    root: PathBuf,
    /// Holds the workspace.
    _around: Scratch,
}

impl Conversation {
    fn at_work() -> Self {
        let around = Scratch::empty();
        let root = around.0.canonicalize().unwrap().join("repository");
        fs::create_dir_all(root.join("spec")).unwrap();
        fs::write(root.join("loft.lock.json"), "{}").unwrap();
        let conversation = Self {
            yard: open(),
            root,
            _around: around,
        };
        let yard = &conversation.yard;
        context(yard, &conversation.here(window(yard, "s2")));
        reply(
            yard,
            &conversation.here(CLIENT.prompt(yard, "s2", "turn-one")),
        );
        works(yard, CLIENT, &["--tree", "."]);
        conversation
    }

    /// `hook`, told from the conversation's workspace.
    fn here(&self, hook: Value) -> Value {
        merged(hook, &json!({ "workspace_roots": [self.root] }))
    }

    fn told(&self) -> Vec<String> {
        told(&queued(&self.yard, WINDOW, "s2"))
    }

    /// The end of the first turn, `interrupted` or by itself.
    fn end(&self, interrupted: bool) -> Value {
        self.here(if interrupted {
            CLIENT.interrupted(&self.yard, "s2", "turn-one")
        } else {
            CLIENT.stop(&self.yard, "s2", "turn-one")
        })
    }

    fn lose(&self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn a_turn_that_ends_once_its_workspace_is_removed_is_closed_and_only_an_interruption_frees_its_task()
 {
    for (interrupted, left) in [(false, "active"), (true, "open")] {
        let conversation = Conversation::at_work();
        let yard = &conversation.yard;
        conversation.lose();
        for _ in 0..2 {
            assert_eq!(reply(yard, &conversation.end(interrupted)), json!({}));
            assert_eq!(conversation.told(), ["turn.start", "turn.end"]);
            assert_eq!(step(yard), left, "interrupted: {interrupted}");
            assert!(taken(yard, "s2"), "the conversation goes on");
        }
        reply(yard, &conversation.here(CLIENT.session_end(yard, "s2")));
        assert_eq!(conversation.told(), ["turn.start", "turn.end"]);
        assert_eq!(step(yard), "open");
        assert!(!taken(yard, "s2"), "until its own end");
    }
}

#[test]
fn a_turn_s_end_settles_nothing_by_a_root_that_is_not_the_one_its_conversation_started_in() {
    let conversation = Conversation::at_work();
    let yard = &conversation.yard;
    let end = conversation.end(true);
    conversation.lose();
    let before = kept(yard);
    let beside = conversation.root.with_file_name("elsewhere");
    let below = conversation.root.join("spec");
    let above = conversation.root.parent().unwrap();
    for roots in [
        json!([beside]),
        json!([below]),
        json!([above]),
        json!([conversation.root, beside]),
        json!([]),
    ] {
        let hook = with(end.clone(), &[("workspace_roots", Some(roots))]);
        assert_eq!(reply(yard, &hook), json!({}), "{hook}");
        assert_eq!(kept(yard), before, "{hook}");
    }
    for more in [
        json!({"session_id": "s3", "conversation_id": "s3"}),
        json!({"subagent_id": "child"}),
        json!({"is_background_agent": true}),
    ] {
        let hook = merged(end.clone(), &more);
        assert_eq!(reply(yard, &hook), json!({}), "{hook}");
        assert_eq!(kept(yard), before, "{hook}");
    }
    let relative = with(end, &[("workspace_roots", Some(json!(["repository"])))]);
    refused(yard, &relative);
    assert_eq!(kept(yard), before);
}

#[test]
fn a_hook_that_ends_nothing_is_refused_once_its_workspace_is_removed() {
    let conversation = Conversation::at_work();
    let yard = &conversation.yard;
    let others = [
        window(yard, "s2"),
        CLIENT.prompt(yard, "s2", "turn-two"),
        CLIENT.begins(yard, "s2", "one", Tool::Reads(CODE)),
        CLIENT.ends(yard, "s2", "one", Tool::Reads(CODE), false),
    ];
    conversation.lose();
    let before = kept(yard);
    for hook in others {
        refused(yard, &conversation.here(hook));
    }
    assert_eq!(kept(yard), before);
}
