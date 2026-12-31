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
use yardlog::actor::act::Channel;
use yardlog::record::body::Verdict;
use yardlog::write::back::back;
use yardlog::write::ship::{Pull, PullState, Unshipped, pull as record};
use yardlog::{Time, YardLog};

use crate::assembly::cycles::planned;
use crate::assembly::{asked, decide, facts, gated, move_to, prove, send};
use crate::common::{answer, at, main_agent, person};
use crate::merge::three_way::as_git_merges;

/// An Assembly whose ship request the person approved, its agent at Ship.
pub fn approved() -> YardLog {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    prove(&mut log, "proof", 9);
    send(
        &mut log,
        &json!([gated("ship-request", "ship", "ship-approved", "Ready.")]),
        10,
    );
    decide(&mut log, "ship-request", Verdict::Approved, 11, &facts());
    move_to(&mut log, "qa", "ship", 12);
    log
}

/// An [`approved`] Assembly whose pull request numbered 7 is recorded in each of `states` in turn.
pub fn recorded(states: &[&str]) -> YardLog {
    let mut log = approved();
    for state in states {
        record(&mut log, &pull(state, 13), &facts()).unwrap();
    }
    log
}

/// An Assembly whose pull request is [`recorded`] in `state`, sent back to Build since.
pub fn sent_back(state: &str) -> YardLog {
    let mut log = recorded(&[state]);
    back(&mut log, &asked("build", "A gap.", 14), &facts()).unwrap();
    log
}

/// A question an agent asks at Ship.
pub fn tag() -> serde_json::Value {
    json!([{"id": "q", "kind": "question", "stage": "ship", "prompt": "Tag it?",
        "header": "Tag", "options": [{"label": "Yes"}, {"label": "No"}]}])
}

/// An Assembly at Ship whose agent asked the questions `q` and `r` together at 20. The person
/// answered one in each of two copies of its Yard Log, `q` at 30 and `r` at 300, which git joined.
pub fn answered_apart() -> YardLog {
    let mut base = approved();
    let question = |id: &str| {
        json!({"id": id, "kind": "question", "stage": "ship", "prompt": id, "header": id,
            "options": [{"label": "Yes"}, {"label": "No"}]})
    };
    send(&mut base, &json!([question("q"), question("r")]), 20);
    let answered = |id: &str, seconds: u64| {
        let mut copy = base.clone();
        answer(&mut copy, id, "Yes", &person(Channel::Page, seconds));
        copy
    };
    as_git_merges(&base, &answered("q", 30), &answered("r", 300)).0
}

/// The pull request numbered 7 in `state`, recorded by the main agent at `seconds`.
pub fn pull(state: &str, seconds: u64) -> Pull {
    Pull {
        url: "https://forge.example/shelf/pull/7".to_owned(),
        number: 7,
        state: PullState::given(state).unwrap(),
        commit: Some(format!("p{seconds}")),
        merge: None,
        shown: None,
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

/// Asserts that `log` refuses each of `pulls` with `error`, and stays as it was.
pub fn refuses(log: &YardLog, pulls: impl IntoIterator<Item = Pull>, error: &Unshipped) {
    for recorded in pulls {
        let mut after = log.clone();
        let refused = record(&mut after, &recorded, &facts());
        assert_eq!(refused.as_ref(), Err(error), "{recorded:?}");
        assert_eq!(&after, log, "{recorded:?}");
    }
}
