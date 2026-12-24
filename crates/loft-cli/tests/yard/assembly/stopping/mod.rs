//! Stopping an Assembly and taking it up again: the person's pause, which holds its agents, and
//! their resume; an interruption once every agent of it goes unheard; and what an agent reads
//! once the Assembly is taken up again; and how the end of a check's run comes to the very Yard Log and
//! agent that started it.

mod github_copilot;
mod grok_build;
mod interrupted;
mod paused;
mod resumed;
mod settled;

use serde_json::{Value, json};

use crate::common::yard::{EPOCH_TEXT, Yard, document};
use crate::yard::assembly::{CHECK, building, checks, started_with};
use crate::yard::grok_build::stopped;

/// An Assembly at Build, whose stage `build` session `s2` of `host` works in once `starts` it and
/// which declares [`CHECK`], every session of it heard now.
fn checking(host: &str, starts: impl FnOnce(&Yard)) -> Yard {
    let yard = building(Yard::with_spec());
    stopped(&yard);
    starts(&yard);
    let stage = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
        "checks": [CHECK]}]);
    let written = yard.write("s2", &stage.to_string(), &["--host", host]);
    assert_eq!(written["outcome"], "written", "{written}");
    let session = format!("{host}~s2");
    yard.heard(&[(&session, EPOCH_TEXT), ("s1", EPOCH_TEXT)]);
    yard
}

/// Each run of the stage `build`, by how it stands and its exit code.
fn runs(yard: &Yard) -> Vec<(String, Value)> {
    let runs = checks::runs(yard).into_iter();
    runs.map(|run| {
        assert_eq!(run["check"], CHECK, "{run}");
        (
            run["state"].as_str().unwrap().to_owned(),
            run["exit"].clone(),
        )
    })
    .collect()
}

fn state(state: &str, exit: Value) -> (String, Value) {
    (state.to_owned(), exit)
}

/// The person's reason for the pause.
const LUNCH: &str = "Lunch first.";

/// An Assembly the person paused, in which a session that `starts` once the guards act at `level`
/// works.
fn paused_at(level: &str, starts: impl FnOnce(&Yard)) -> Yard {
    let mut yard = started_with(Yard::new());
    yard.git = yard.git.with_config("loft.guards", level);
    stopped(&yard);
    starts(&yard);
    pause(&yard);
    yard
}

/// The person pauses the Assembly of `yard`.
fn pause(yard: &Yard) {
    let pause = ["assembly", "pause", "--session", "s1", "--reason", LUNCH];
    let paused = document("assembly-pause", &yard.run(&pause));
    assert_eq!(paused["outcome"], "paused", "{paused}");
}

/// Asserts that `words`, which refuse a call, say that the Assembly is paused, why and how that ends.
fn says_paused(words: &str) {
    for said in ["`assembly-paused`", LUNCH, "loft yard assembly resume"] {
        assert!(words.contains(said), "{words}");
    }
}

/// The person resumes the Assembly of `yard`.
fn resume(yard: &Yard) {
    let resume = ["assembly", "resume", "--session", "s1"];
    let resumed = document("assembly-resume", &yard.run(&resume));
    assert_eq!(resumed["outcome"], "resumed", "{resumed}");
}
