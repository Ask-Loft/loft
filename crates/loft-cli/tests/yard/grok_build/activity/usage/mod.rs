//! What a turn took, which each client tells of as the turn ends: the Agents Window in its `stop`, the
//! Terminal UI in the session's `usage.json` in Grok's home. Each group of requests of a served turn
//! reaches Yard once, before the turn's end, and nothing else of what either client says does.

mod delegated;
mod page;
mod saved;
mod shares;
mod store;
mod window;

use std::fs;

use serde_json::{Value, json};

use super::super::native::{BOTH, Client, Tool, merged};
use super::super::{
    COMMIT, HOOK, SECRET, begun, keeps_none_of, open, queued, reply, requests, serves, staged,
    state, state_path, together, told, with,
};
use super::{all, log};
use crate::common::yard::Yard;
use crate::common::yard::events::tokens as spent;
use crate::yard::agents::on_request::on_request;
use store::{MODEL, Share, Store, model, sum, turn};

/// What a turn took in all: its whole input, what of it was read from the cache and written to it, and its
/// output.
pub const TOOK: [u64; 4] = [107, 33, 0, 19];

/// The fields by which a `stop` of the Agents Window gives `took`.
pub fn counts([input, read, write, output]: [u64; 4]) -> Value {
    json!({"input_tokens": input, "cache_read_tokens": read, "cache_write_tokens": write,
        "output_tokens": output})
}

/// The stop of `client`'s turn `id` of `session`, which tells that the turn `took` that much.
fn ends(client: Client, yard: &Yard, session: &str, id: &str, took: [u64; 4]) -> Value {
    ends_on(client, yard, session, id, &[model(MODEL, took, 1)])
}

/// The same of a turn that several `models` answered, whose shares only the Terminal UI tells apart.
fn ends_on(client: Client, yard: &Yard, session: &str, id: &str, models: &[Share]) -> Value {
    let stop = client.stop(yard, session, id);
    match client {
        Client::Window => merged(stop, &counts(sum(models))),
        Client::Terminal => {
            Store::of(yard, session).saves(&[turn(id, models)]);
            stop
        }
    }
}

/// The turn and the tokens of each group of `client`'s session `s2` that waits for a page server.
fn waiting(yard: &Yard, client: Client) -> Vec<(String, Value)> {
    let events = queued(yard, client.host(), "s2");
    let groups = requests(&events).into_iter();
    groups
        .map(|group| {
            let turn = group["turn"].as_str().unwrap().to_owned();
            (turn, group["tokens"].clone())
        })
        .collect()
}

/// The one group a turn left that took [`TOOK`].
fn one(turn: &str) -> Vec<(String, Value)> {
    vec![(turn.to_owned(), spent(74, 33, 0, 19))]
}

/// A repository in which `client`'s session `s2` began the turn `turn-one`.
fn prompted(client: Client) -> Yard {
    let yard = begun(client);
    reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
    yard
}

#[test]
fn a_turn_s_usage_is_told_of_once_as_a_group_before_its_end_whether_or_not_a_tool_ran() {
    for client in BOTH {
        for tool in [false, true] {
            let yard = prompted(client);
            let runs = Tool::Runs("ls");
            if tool {
                reply(&yard, &client.begins(&yard, "s2", "one", runs));
                reply(&yard, &client.ends(&yard, "s2", "one", runs, false));
            }
            let stop = ends(client, &yard, "s2", "turn-one", TOOK);
            // The reply holds nothing of what was counted.
            for _ in 0..2 {
                assert_eq!(reply(&yard, &stop), json!({}), "{client:?}");
            }
            let events = queued(&yard, client.host(), "s2");
            let calls: &[&str] = if tool {
                &["tool.start one", "tool.end one"]
            } else {
                &[]
            };
            let whole = [&["turn.start"], calls, &["request", "turn.end"]].concat();
            assert_eq!(told(&events), whole, "{client:?}");
            let [group] = requests(&events)[..] else {
                panic!("{events:?}");
            };
            assert_eq!(group["tokens"], spent(74, 33, 0, 19), "{client:?}");
            // Only the Terminal UI says how many requests the turn made.
            let known = match client {
                Client::Window => json!({}),
                Client::Terminal => json!({"calls": 1}),
            };
            assert_eq!(group["group"], known);
            assert_eq!(group["model"], MODEL);
            assert_eq!(group["turn"], "turn-one");
            assert_eq!(group["at"], events.last().unwrap()["at"]);
            for unsaid in ["agent", "tools", "usageSource", "others", "provider"] {
                assert!(group.get(unsaid).is_none(), "{group}");
            }
            // The turn's end repeats none of it.
            assert!(events.last().unwrap().get("tokens").is_none());
            keeps_none_of(&yard, &[SECRET]);
        }
    }
}

#[test]
fn stops_that_run_at_once_or_come_later_with_other_counts_add_no_second_copy() {
    for client in BOTH {
        let yard = prompted(client);
        let stop = ends(client, &yard, "s2", "turn-one", TOOK);
        let stops = vec![stop; 6];
        together(&HOOK, &yard, &stops);
        assert_eq!(waiting(&yard, client), one("turn-one"), "{client:?}");
        let other = ends(client, &yard, "s2", "turn-one", [900, 0, 0, 90]);
        let prompt = client.prompt(&yard, "s2", "turn-one");
        // The same turn told of again, also once the session was resumed and from its very prompt.
        reply(&yard, &other);
        reply(&yard, &client.start(&yard, "s2"));
        all(&yard, &[other.clone(), prompt, other]);
        assert_eq!(waiting(&yard, client), one("turn-one"), "{client:?}");
        let whole = told(&queued(&yard, client.host(), "s2"));
        assert_eq!(whole, ["turn.start", "request", "turn.end"], "{client:?}");
    }
}

#[test]
fn a_resumed_session_tells_of_its_next_turn_alone() {
    for client in BOTH {
        let yard = prompted(client);
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        reply(&yard, &client.session_end(&yard, "s2"));
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        let stop = client.stop(&yard, "s2", "turn-two");
        let stop = match client {
            Client::Window => merged(stop, &counts([200, 50, 20, 6])),
            Client::Terminal => {
                // The file goes on with the turns it held.
                Store::of(&yard, "s2").saves(&[
                    turn("turn-one", &[model(MODEL, TOOK, 1)]),
                    turn("turn-two", &[model(MODEL, [200, 50, 20, 6], 3)]),
                ]);
                stop
            }
        };
        reply(&yard, &stop);
        let next = ("turn-two".to_owned(), spent(130, 50, 20, 6));
        let whole = [one("turn-one"), vec![next]].concat();
        assert_eq!(waiting(&yard, client), whole, "{client:?}");
    }
}

#[test]
fn a_turn_whose_prompt_yard_client_did_not_serve_tells_of_no_usage() {
    for client in BOTH {
        // The hook was installed in the middle of the turn.
        let yard = begun(client);
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        assert_eq!(waiting(&yard, client), [], "{client:?}");
        // Yard Client waited to be asked, and the prompt that asks begins the first served turn.
        let yard = on_request(open());
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        assert_eq!(waiting(&yard, client), [], "{client:?}");
        let asks = client.prompt(&yard, "s2", "turn-two");
        reply(&yard, &merged(asks, &json!({"prompt": "Use Yard"})));
        // A late end of the turn before it is no end of it.
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        reply(&yard, &ends(client, &yard, "s2", "turn-two", TOOK));
        assert_eq!(waiting(&yard, client), one("turn-two"), "{client:?}");
    }
}

#[test]
fn a_stop_of_a_turn_that_is_not_under_way_or_that_names_none_tells_of_no_usage() {
    for client in BOTH {
        let yard = prompted(client);
        // The next prompt replaced the first turn, whose end comes late.
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        assert_eq!(waiting(&yard, client), [], "{client:?}");
        // The client may end a turn as it closes, without its name.
        for unnamed in [None, Some(json!("")), Some(json!(7))] {
            let yard = prompted(client);
            let stop = ends(client, &yard, "s2", "turn-one", TOOK);
            reply(&yard, &with(stop, &[(client.turn(), unnamed)]));
            let kinds = told(&queued(&yard, client.host(), "s2"));
            assert_eq!(kinds, ["turn.start", "turn.end"], "{client:?}");
        }
    }
}

#[test]
fn neither_a_subagent_s_stop_nor_another_session_s_tells_of_the_main_agent_s_usage() {
    for client in BOTH {
        let yard = prompted(client);
        let stop = ends(client, &yard, "s2", "turn-one", TOOK);
        let field = match client {
            Client::Window => "subagent_id",
            Client::Terminal => "subagentId",
        };
        reply(&yard, &merged(stop, &json!({ field: "child" })));
        reply(&yard, &ends(client, &yard, "s3", "turn-one", TOOK));
        for session in ["s2", "s3"] {
            let events = queued(&yard, client.host(), session);
            assert_eq!(
                requests(&events),
                Vec::<&Value>::new(),
                "{client:?} {session}"
            );
        }
        // The main agent's own still does.
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        assert_eq!(waiting(&yard, client), one("turn-one"), "{client:?}");
    }
}

#[test]
fn an_interrupted_or_failed_turn_tells_of_what_its_client_counted_for_it() {
    for client in BOTH {
        let yard = prompted(client);
        ends(client, &yard, "s2", "turn-one", TOOK);
        let interrupted = client.interrupted(&yard, "s2", "turn-one");
        let interrupted = match client {
            Client::Window => merged(interrupted, &counts(TOOK)),
            Client::Terminal => interrupted,
        };
        reply(&yard, &interrupted);
        assert_eq!(waiting(&yard, client), one("turn-one"), "{client:?}");
    }
    let yard = prompted(Client::Terminal);
    let stop = ends(Client::Terminal, &yard, "s2", "turn-one", TOOK);
    let failed = [
        ("hookEventName", Some(json!("stop_failure"))),
        ("hook_event_name", None),
    ];
    reply(&yard, &with(stop, &failed));
    assert_eq!(waiting(&yard, Client::Terminal), one("turn-one"));
}

#[test]
fn usage_that_cannot_be_used_changes_no_judgment_of_a_guard_and_no_other_activity() {
    for client in BOTH {
        let yard = staged(client, "enforce");
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let bad = [32, 33, 0, 19];
        let stop = ends(client, &yard, "s2", "turn-one", bad);
        let commit = client.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
        let before = reply(&yard, &commit);
        assert!(before.to_string().contains("deny"), "{client:?} {before}");
        // A session of the Terminal UI whose folder is a file has no usage to read at all.
        let sessions = yard.scratch.home().join(".grok/agent-host/sessions");
        if client == Client::Terminal {
            fs::remove_dir_all(&sessions).unwrap();
            fs::write(&sessions, "SECRET").unwrap();
        }
        assert_eq!(reply(&yard, &stop), json!({}), "{client:?}");
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        let commit = client.begins(&yard, "s2", "two", Tool::Runs(COMMIT));
        assert_eq!(reply(&yard, &commit), before, "{client:?}");
        let events = queued(&yard, client.host(), "s2");
        let refused = |call: &str| {
            let (starts, ends) = (format!("tool.start {call}"), format!("tool.end {call}"));
            ["turn.start".to_owned(), starts, "guard".to_owned(), ends]
        };
        let one = [&refused("one")[..], &["turn.end".to_owned()]].concat();
        let turns = [&one[..], &refused("two")].concat();
        let kept = told(&events).into_iter().filter(|kind| kind != "request");
        assert_eq!(kept.collect::<Vec<_>>(), turns, "{client:?}");
        let sums: Vec<_> = (requests(&events).iter())
            .map(|group| group["tokens"].clone())
            .collect();
        let output = match client {
            Client::Window => vec![json!({"output": 19})],
            Client::Terminal => Vec::new(),
        };
        assert_eq!(sums, output, "{client:?}");
        keeps_none_of(&yard, &[SECRET]);
    }
}

#[test]
fn a_group_whose_receipt_was_lost_is_posted_again_as_it_was_and_kept_once() {
    for client in BOTH {
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        let kept = state(&yard, client.host(), "s2");
        let _served = serves(&yard);
        reply(&yard, &client.start(&yard, "s2"));
        let first = log(&yard, client);
        assert_eq!(told(&first), ["turn.start", "request", "turn.end"]);
        let mut lost = state(&yard, client.host(), "s2");
        lost["in_flight"] = kept["events"].clone();
        fs::write(state_path(&yard, client.host(), "s2"), lost.to_string()).unwrap();
        reply(&yard, &client.start(&yard, "s2"));
        assert_eq!(log(&yard, client), first, "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

#[test]
fn an_older_prompt_cannot_replace_the_turn_under_way_or_charge_another_model() {
    for client in BOTH {
        let yard = prompted(client);
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let changed = [model("another", [200, 50, 20, 6], 1)];
        reply(&yard, &ends_on(client, &yard, "s2", "turn-one", &changed));
        reply(&yard, &ends(client, &yard, "s2", "turn-two", TOOK));
        assert_eq!(
            waiting(&yard, client),
            [one("turn-one"), one("turn-two")].concat(),
            "{client:?}"
        );
    }
}

#[test]
fn a_prompt_of_a_turn_long_past_is_known_for_one_however_many_came_after_it() {
    for client in BOTH {
        let yard = prompted(client);
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        // A thousand turns more than the hooks of a test can tell of.
        let mut long = state(&yard, client.host(), "s2");
        let past = long["past"].as_array_mut().unwrap();
        assert_eq!(past[..], [json!("turn-one")], "{client:?}");
        past.extend((0..1000).map(|at| json!(format!("a-turn-{at}"))));
        fs::write(state_path(&yard, client.host(), "s2"), long.to_string()).unwrap();
        for turn in ["turn-three", "turn-four", "turn-one"] {
            reply(&yard, &client.prompt(&yard, "s2", turn));
        }
        let changed = [model("another", [200, 50, 20, 6], 1)];
        reply(&yard, &ends_on(client, &yard, "s2", "turn-one", &changed));
        reply(&yard, &ends(client, &yard, "s2", "turn-four", TOOK));
        let whole = [one("turn-one"), one("turn-four")].concat();
        assert_eq!(waiting(&yard, client), whole, "{client:?}");
    }
}

#[test]
fn a_reused_placeholder_keeps_both_turns_without_importing_usage() {
    let client = Client::Terminal;
    let yard = begun(client);
    for _ in 0..2 {
        reply(&yard, &client.prompt(&yard, "s2", "unfinished:1"));
        reply(&yard, &ends(client, &yard, "s2", "unfinished:1", TOOK));
    }
    assert_eq!(
        told(&queued(&yard, client.host(), "s2")),
        ["turn.start", "turn.end", "turn.start", "turn.end"]
    );
}
