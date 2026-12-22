//! The person's pause of an Assembly in either client of Grok Build: it leaves the agent that works
//! there only the calls that read Yard Log or resume the Assembly, however strictly the repository
//! has the guards act.

use serde_json::json;

use crate::common::Scratch;
use crate::common::yard::{ASK, Yard, document};
use crate::yard::assembly::started_with;
use crate::yard::grok_build::guards::breaches;
use crate::yard::grok_build::native::{BOTH, Client, Tool, merged};
use crate::yard::grok_build::{CODE, SECRET, reply, stopped};

/// The person's reason for the pause.
const LUNCH: &str = "Lunch first.";

/// `yard` with its guards only recording, and `client`'s session `s2` started in it.
fn recording(mut yard: Yard, client: Client) -> Yard {
    yard.git = yard.git.with_config("loft.guards", "record");
    stopped(&yard);
    reply(&yard, &client.start(&yard, "s2"));
    yard
}

/// An Assembly the person paused, in which `client`'s session `s2` works.
fn paused(client: Client) -> Yard {
    let yard = recording(started_with(Yard::new()), client);
    let pause = ["assembly", "pause", "--session", "s1", "--reason", LUNCH];
    let paused = document("assembly-pause", &yard.run(&pause));
    assert_eq!(paused["outcome"], "paused", "{paused}");
    yard
}

/// `loft yard` with `words`, as the main agent of `client`'s session `s2`.
fn own(client: Client, words: &str) -> String {
    format!("loft yard {words} --host {} --session=s2", client.host())
}

#[test]
fn a_paused_assembly_denies_every_tool_call_of_either_client_but_a_read_or_a_resume() {
    for client in BOTH {
        let yard = paused(client);
        let begins = |call, tool| client.begins(&yard, "s2", call, tool);
        let unnamed = merged(
            begins("unnamed", Tool::Runs("ls")),
            &json!({"tool_use_id": " ", "toolUseId": " "}),
        );
        let write = own(client, "write --input - --format json");
        let both = format!("{} && ls", own(client, "read"));
        let held = [
            begins("edit", Tool::Writes("README.md")),
            begins("delete", Tool::Deletes(CODE)),
            begins("read", Tool::Reads(CODE)),
            begins("shell", Tool::Runs("cargo test")),
            begins("commit", Tool::Runs("git commit -m done")),
            begins("write", Tool::Runs(&write)),
            begins("both", Tool::Runs(&both)),
            begins("none", Tool::Runs("")),
            client.begins(&yard, "s2", "other", Tool::Searches(SECRET)),
            unnamed,
        ];
        for hook in &held {
            let words = client.refusal(&reply(&yard, hook));
            for said in ["`assembly-paused`", LUNCH, "loft yard assembly resume"] {
                assert!(words.contains(said), "{hook}: {words}");
            }
        }
        let refused = ("assembly-paused".to_owned(), "refused".to_owned());
        assert_eq!(breaches(&yard, client), vec![refused; held.len()]);
        for (call, words) in [
            ("reads", "read --mark-read --format json"),
            ("resumes", "assembly resume --format json"),
        ] {
            let line = own(client, words);
            let through = client.begins(&yard, "s2", call, Tool::Runs(&line));
            assert_eq!(reply(&yard, &through), client.allowed(), "{words}");
        }
        let resume = ["assembly", "resume", "--session", "s1"];
        let resumed = document("assembly-resume", &yard.run(&resume));
        assert_eq!(resumed["outcome"], "resumed", "{resumed}");
        for hook in &held {
            assert_eq!(reply(&yard, hook), client.allowed(), "{hook}");
        }
    }
}

#[test]
fn a_pause_holds_only_the_agents_that_work_in_its_assembly_and_their_commits_anywhere() {
    for client in BOTH {
        let yard = paused(client);
        let there = Scratch::with_reading_list();
        let tree = there.0.canonicalize().unwrap().display().to_string();
        // Another agent's Yard Log lies there, in no Assembly.
        yard.write("another", ASK, &["--tree", &tree]);
        let line = format!("git -C {tree} commit -m done");
        let commit = client.begins(&yard, "s2", "there", Tool::Runs(&line));
        let words = client.refusal(&reply(&yard, &commit));
        assert!(words.contains("`assembly-paused`"), "{words}");
        // Once the agent's own working stage lies there, the pause here is none of its.
        let stage = json!([{"id": "s", "kind": "stage", "title": "S", "status": "active"}]);
        let written = yard.write(
            "s2",
            &stage.to_string(),
            &["--host", client.host(), "--tree", &tree],
        );
        assert_eq!(written["outcome"], "written", "{written}");
        for hook in [
            client.begins(&yard, "s2", "shell", Tool::Runs("cargo test")),
            client.begins(&yard, "s2", "other", Tool::Searches(SECRET)),
        ] {
            assert_eq!(reply(&yard, &hook), client.allowed(), "{hook}");
        }
    }
}
