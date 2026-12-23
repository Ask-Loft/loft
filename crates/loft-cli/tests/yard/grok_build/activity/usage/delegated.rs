//! What the turns of a T3 delegate took, and of a session that launches one: a link and a launch change
//! nothing of what is counted, and a prompt told of again links nothing.

use super::super::super::native::{BOTH, Tool};
use super::super::super::{open, queued, reply, requests, told};
use super::{TOOK, ends, one, waiting};
use crate::yard::agents::delegates::{Host, TASK, claude_launches, launches, link, sent};

#[test]
fn a_child_s_first_prompt_told_of_again_takes_no_launch_and_counts_no_turn_again() {
    for client in BOTH {
        let (yard, host) = (open(), Host::Grok(client));
        // A prompt with the task from an agent, in the turn `turn`.
        let hears = |turn| host.hears(&yard, &host.prompts(&yard, "s2", turn, &sent(TASK)));
        claude_launches(&yard, "call-1");
        reply(&yard, &client.start(&yard, "s2"));
        hears("turn-one");
        let linked = link(&yard, host, "s2");
        assert_eq!(linked["launcher"], Host::Claude.main("s1"), "{client:?}");
        let stop = ends(client, &yard, "s2", "turn-one", TOOK);
        reply(&yard, &stop);
        // The same task again waits for a child of its own, whichever turn's prompt is told of.
        claude_launches(&yard, "call-2");
        for turn in ["turn-one", "turn-two", "turn-one"] {
            hears(turn);
        }
        reply(&yard, &stop);
        reply(&yard, &ends(client, &yard, "s2", "turn-two", TOOK));
        assert_eq!(link(&yard, host, "s2"), linked, "{client:?}");
        assert_eq!(launches(&yard).len(), 1, "{client:?}");
        let both = [one("turn-one"), one("turn-two")].concat();
        assert_eq!(waiting(&yard, client), both, "{client:?}");
        let turn = ["turn.start", "request", "turn.end"];
        let events = queued(&yard, client.host(), "s2");
        assert_eq!(told(&events), [turn, turn].concat(), "{client:?}");
    }
}

#[test]
fn a_turn_that_launches_a_child_keeps_the_launch_beside_its_call_and_its_usage() {
    for client in BOTH {
        let (yard, host) = (open(), Host::Grok(client));
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        host.hears(&yard, &host.launches(&yard, "s2", "one", TASK));
        let searched = Tool::Searches("");
        reply(&yard, &client.ends(&yard, "s2", "one", searched, false));
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        assert_eq!(launches(&yard)[0]["launcher"], host.main("s2"));
        let events = queued(&yard, client.host(), "s2");
        let whole = [
            "turn.start",
            "tool.start one",
            "tool.end one",
            "request",
            "turn.end",
        ];
        assert_eq!(told(&events), whole, "{client:?}");
        assert_eq!(requests(&events).len(), 1);
    }
}
