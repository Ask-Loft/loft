//! How an Assembly's cycle ends other than at a gate: sent back to an earlier station, merged as
//! shipped, through its pull request or as the base branch shows it, or dropped.

mod back;
mod drop;
mod held;
mod idle;
mod labels;
mod seen;
mod ship;

use serde_json::json;
use yardlog::record::body::Verdict;
use yardlog::write::ship::{Pull, PullState};
use yardlog::{Time, YardLog};

use crate::assembly::cycles::planned;
use crate::assembly::{decide, facts, gated, move_to, prove, send};
use crate::common::{at, main_agent};

/// An Assembly whose ship request the person approved, its agent at Ship.
pub fn approved() -> YardLog {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    prove(&mut log, 9);
    send(
        &mut log,
        &json!([gated("ship-request", "ship", "ship-approved", "Ready.")]),
        10,
    );
    decide(&mut log, "ship-request", Verdict::Approved, 11, &facts());
    move_to(&mut log, "qa", "ship", 12);
    log
}

/// A question an agent asks at Ship.
pub fn tag() -> serde_json::Value {
    json!([{"id": "q", "kind": "question", "stage": "ship", "prompt": "Tag it?",
        "header": "Tag", "options": [{"label": "Yes"}, {"label": "No"}]}])
}

/// The pull request numbered 7 in `state`, recorded by the main agent at `seconds`.
pub fn pull(state: &str, seconds: u64) -> Pull {
    Pull {
        url: "https://forge.example/shelf/pull/7".to_owned(),
        number: 7,
        state: PullState::given(state).unwrap(),
        commit: Some(format!("p{seconds}")),
        merge: None,
        at: at(seconds),
        agent: main_agent(),
    }
}

/// The pull request numbered 7 recorded at `seconds` as merged with the commit `m1`, the forge
/// giving when it was merged where `merged_at` is.
pub fn merged_pull(seconds: u64, merged_at: Option<Time>) -> Pull {
    Pull {
        merge: Some(("m1".to_owned(), merged_at)),
        ..pull("merged", seconds)
    }
}
