//! An Assembly along its line through the commands: the person's approval of the block that
//! serves the gate ending a station, in the terminal or on the page, moves it on and ends the
//! cycle with the commits made in it; and the batches the line refuses, which change no file.

use serde_json::{Value, json};

use super::{
    STARTED, approve, assembly, commit, gate_states, gated, moving, specified, started,
    started_with,
};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard, document};

/// A commit made at Order.
const SKETCHED: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
/// A commit made at Specify.
const SPECIFIED: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

#[test]
fn approving_the_intent_in_the_terminal_moves_the_assembly_on_with_the_commits_made_at_order() {
    let mut yard = started();
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    commit(
        &mut yard,
        SKETCHED,
        1_700_000_100,
        "Sketch the shelf",
        "notes.md",
    );
    approve(&yard, "intent");
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "specify");
    let order = &assembly["cycles"][0];
    assert_eq!(order["head"], STARTED);
    let end = &order["end"];
    assert_eq!(end["how"], "gate");
    assert_eq!(end["gate"], "intent-agreed");
    assert_eq!(end["head"], SKETCHED);
    let commits = end["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1, "{end}");
    assert_eq!(commits[0]["hash"], SKETCHED);
    assert_eq!(commits[0]["subject"], "Sketch the shelf");
    assert_eq!(commits[0]["author"], "Ada Reader <ada@example.com>");
    assert_eq!(
        commits[0]["files"],
        json!([{ "path": "notes.md", "added": 3, "removed": 1 }])
    );
    let specify = &assembly["cycles"][1];
    assert_eq!(specify["station"], "specify");
    assert_eq!(specify["head"], SKETCHED);
    assert_eq!(specify["started"], end["act"]);
}

#[test]
fn a_cycle_s_commits_stay_recorded_after_the_branch_s_history_is_rewritten() {
    let mut yard = started();
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    commit(
        &mut yard,
        SKETCHED,
        1_700_000_100,
        "Sketch the shelf",
        "notes.md",
    );
    approve(&yard, "intent");
    // The branch rebased onto other history: neither commit is reached any longer.
    let mut rebased = Yard::new();
    commit(
        &mut rebased,
        SPECIFIED,
        1_700_000_200,
        "Rebased",
        "notes.md",
    );
    yard.git = rebased.git;
    let assembly = assembly(&yard);
    let end = &assembly["cycles"][0]["end"];
    assert_eq!(end["commits"][0]["hash"], SKETCHED, "{end}");
}

#[test]
fn a_read_gives_the_intent_and_each_gate_with_the_approval_that_passed_it() {
    let yard = started();
    let not_reached = |id: &str| (id.to_owned(), "not reached".to_owned());
    let all = [
        "intent-agreed",
        "spec-approved",
        "plan-approved",
        "ship-approved",
    ];
    assert_eq!(gate_states(&assembly(&yard)), all.map(not_reached));
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    let sent = assembly(&yard);
    assert_eq!(sent["gates"][0]["state"], "waits on you");
    assert!(sent.get("intent").is_none(), "{sent}");
    approve(&yard, "intent");
    let read = yard.read("s1", &[]);
    let agreed = &read["yardLog"]["assembly"];
    let gate = &agreed["gates"][0];
    assert_eq!(gate["state"], "passed");
    assert_eq!(gate["station"], "order");
    assert_eq!(gate["passed"]["channel"], "terminal");
    assert_eq!(gate["passed"]["act"]["by"]["name"], "Ada Reader");
    let intent = crate::common::yard::block(&read, "intent");
    assert_eq!(gate["passed"]["block"], intent["key"]);
    assert_eq!(agreed["intent"]["block"], intent["key"]);
    assert_eq!(agreed["intent"]["id"], "intent");
    assert_eq!(agreed["intent"]["number"], 1);
    assert_eq!(agreed["intent"]["version"], intent["version"]["key"]);
}

#[test]
fn a_gate_approved_on_the_page_ends_the_cycle_as_one_approved_in_the_terminal_does() {
    let yard = started();
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let answers = json!({
        "tree": tree,
        "branch": BRANCH,
        "answers": [{ "block": "intent", "verdict": "approved" }],
    });
    let answered = served.post_as_page("/api/answer", &answers);
    assert_eq!(answered.status, 200, "{}", answered.json());
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "specify");
    assert_eq!(assembly["cycles"][0]["end"]["how"], "gate");
    assert_eq!(assembly["cycles"][0]["end"]["head"], STARTED);
    assert_eq!(assembly["cycles"][0]["end"]["commits"], json!([]));
    assert_eq!(assembly["gates"][0]["passed"]["channel"], "page");
}

#[test]
fn an_assembly_walks_the_line_through_the_person_s_approvals_each_cycle_with_its_commits() {
    let mut yard = started_with(Yard::with_spec());
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    yard.write("s1", &moving("order", "specify"), &[]);
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    commit(
        &mut yard,
        SPECIFIED,
        1_700_000_200,
        "Specify the shelf",
        "spec/shelf.yaml",
    );
    approve(&yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    yard.write("s1", &moving("build", "qa"), &[]);
    yard.write("s1", &moving("qa", "ship"), &[]);
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "ship");
    let cycles = assembly["cycles"].as_array().unwrap();
    let walked: Vec<(&str, &str)> = cycles
        .iter()
        .map(|cycle| {
            let how = cycle["end"]["how"].as_str().unwrap_or("current");
            (cycle["station"].as_str().unwrap(), how)
        })
        .collect();
    assert_eq!(
        walked,
        [
            ("order", "gate"),
            ("specify", "gate"),
            ("build", "stage"),
            ("qa", "stage"),
            ("ship", "current"),
        ]
    );
    let hashes = |cycle: &Value| -> Vec<String> {
        cycle["end"]["commits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|commit| commit["hash"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(hashes(&cycles[0]), Vec::<String>::new());
    assert_eq!(hashes(&cycles[1]), [SPECIFIED]);
    assert_eq!(hashes(&cycles[2]), Vec::<String>::new());
    let passed: Vec<(String, String)> = gate_states(&assembly);
    assert_eq!(passed[2], ("plan-approved".to_owned(), "passed".to_owned()));
    assert_eq!(
        passed[3],
        ("ship-approved".to_owned(), "not reached".to_owned())
    );
}

#[test]
fn a_stage_made_active_past_a_gate_not_passed_is_refused_naming_the_gate_and_no_file_changes() {
    let yard = started();
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1"], &moving("order", "specify"));
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`intent-agreed`"), "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn an_agent_writing_the_outcome_of_a_gated_block_is_refused_saying_only_the_person_passes_it() {
    let yard = started();
    let before = snapshot(&yard.scratch.0);
    let batch = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "I",
                        "markdown": "M", "gate": "intent-agreed",
                        "outcome": {"verdict": "approved"}}]);
    let output = yard.run_with(&["write", "--session", "s1"], &batch.to_string());
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    assert!(
        refused["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|error| error["message"]
                .as_str()
                .unwrap()
                .contains("only the person passes a gate")),
        "{refused}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}
