//! An Assembly along its line through the commands: the person's approval of the block that
//! serves the gate ending a station, in the terminal or on the page, moves it on and ends the
//! cycle with the commits made in it; and the batches the line refuses, which change no file.

use serde_json::{Value, json};

use super::{
    SERVED, STARTED, answering, approve, assembly, commit, gate_states, gated, moving, planned,
    sized, specified, specifying, started, started_with, work,
};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard, document};

/// A commit made at Intent.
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

/// Writes `batch` with `extra` arguments, which is refused and changes no file: its errors'
/// messages.
fn refused(yard: &Yard, batch: &Value, extra: &[&str]) -> Vec<String> {
    let before = snapshot(&yard.scratch.0);
    let args = [&["write", "--session", "s1"], extra].concat();
    let output = yard.run_with(&args, &batch.to_string());
    assert_eq!(output.status.code(), Some(1), "{batch}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let refused = document("write", &output);
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

/// Asserts that `messages` is one message that holds each of `words`.
fn says(messages: &[String], words: &[&str]) {
    assert_eq!(messages.len(), 1, "{messages:?}");
    for word in words {
        assert!(messages[0].contains(word), "{word}: {messages:?}");
    }
}

#[test]
fn a_block_the_person_decides_a_gate_by_is_refused_without_its_gate_or_its_text() {
    let yard = started();
    let intent = |fields: Value| {
        let mut block = json!({"id": "intent", "kind": "approval", "stage": "order",
                               "title": "I", "markdown": "A shelf.", "gate": "intent-agreed"});
        for (field, value) in fields.as_object().unwrap() {
            block[field] = value.clone();
        }
        json!([block])
    };
    let gateless = refused(&yard, &intent(json!({"gate": null})), &[]);
    says(
        &gateless,
        &[
            "block `intent`, field `gate`",
            "is required",
            "`intent-agreed`",
        ],
    );
    let blank = refused(&yard, &intent(json!({"markdown": " \n"})), &["--send"]);
    says(&blank, &["block `intent`, field `markdown`", "is blank"]);
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "P",
                       "markdown": "1. Build."}]);
    says(
        &refused(&yard, &plan, &[]),
        &["field `gate`", "`plan-approved`"],
    );
}

#[test]
fn a_gate_s_block_sent_out_of_its_turn_is_refused_naming_the_gate_and_where_the_assembly_stands() {
    let yard = specifying(Yard::with_spec());
    let plan: Value = serde_json::from_str(&gated("plan", "build", "plan-approved")).unwrap();
    let early = refused(&yard, &plan, &["--send"]);
    says(
        &early,
        &["field `gate`", "is at `specify`", "`plan-approved`"],
    );
    let drafted = yard.write("s1", &plan.to_string(), &[]);
    assert_eq!(drafted["outcome"], "written", "{drafted}");
    let again: Value = serde_json::from_str(&gated("again", "order", "intent-agreed")).unwrap();
    let late = refused(&yard, &again, &["--send"]);
    says(
        &late,
        &["field `gate`", "is at `specify`", "has left `order`"],
    );
}

#[test]
fn a_stage_that_passes_over_qa_or_leaves_a_task_of_build_is_refused_naming_it() {
    let yard = planned(Yard::with_spec());
    let mut skips: Value = serde_json::from_str(&moving("build", "ship")).unwrap();
    skips.as_array_mut().unwrap().push(work("done"));
    says(
        &refused(&yard, &skips, &[]),
        &["block `ship`, field `status`", "`qa`"],
    );
    let mut leaves: Value = serde_json::from_str(&moving("build", "qa")).unwrap();
    leaves[2] = work("active");
    says(
        &refused(&yard, &leaves, &[]),
        &["block `qa`, field `status`", "`work`"],
    );
    assert_eq!(assembly(&yard)["station"], "build");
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

#[test]
fn an_intent_sent_with_no_aim_or_an_aim_with_no_reason_is_refused_and_no_file_changes() {
    let yard = started();
    let mut intent: Value =
        serde_json::from_str(&gated("intent", "order", "intent-agreed")).unwrap();
    intent[0]["aims"] = json!([]);
    says(
        &refused(&yard, &intent, &["--send"]),
        &["block `intent`, field `aims`", "holds no aim"],
    );
    intent[0]["aims"] = json!([{"aim": "A shelf."}]);
    says(
        &refused(&yard, &intent, &["--send"]),
        &["block `intent`, field `aims`", "no reason", "A shelf."],
    );
}

#[test]
fn an_intent_sent_with_no_size_or_a_faulty_split_is_refused_naming_each_fault_and_no_file_changes()
{
    let yard = started();
    let mut intent: Value =
        serde_json::from_str(&gated("intent", "order", "intent-agreed")).unwrap();
    intent[0]["size"] = Value::Null;
    let size_it = "size the work with `loft yard assembly size`";
    says(
        &refused(&yard, &intent, &["--send"]),
        &["block `intent`, field `size`", "holds no size", size_it],
    );
    intent[0]["size"] = sized();
    intent[0]["size"]["size"] = json!("XXL");
    says(
        &refused(&yard, &intent, &[]),
        &["field `size.size`", "`S`, `M`, `L`, `XL`", size_it],
    );
    intent[0]["size"] = sized();
    let part = |name: &str, aim: u32| json!({"name": name, "aims": [aim], "size": "M", "hiddenBy": "It is not listed."});
    for (split, words) in [
        (
            json!([part("Keep a shelf", 2)]),
            "the sub-assembly 1 (\"Keep a shelf\") names the aim 2",
        ),
        (
            json!([part("Keep a shelf", 1), part("Share it", 1)]),
            "the aim 1 is given to the sub-assembly 1 (\"Keep a shelf\") and the sub-assembly 2 \
             (\"Share it\")",
        ),
        (
            json!([{"aims": [1]}]),
            "the sub-assembly 1 lacks `name`, `size`, `hiddenBy`",
        ),
    ] {
        intent[0]["split"] = split;
        says(
            &refused(&yard, &intent, &["--send"]),
            &["block `intent`, field `split`", words],
        );
    }
}

#[test]
fn a_split_sizing_a_part_as_the_intent_s_size_is_read_as_the_word_and_one_in_neither_shape_is_refused()
 {
    let yard = started();
    let mut intent: Value =
        serde_json::from_str(&gated("intent", "order", "intent-agreed")).unwrap();
    let part = |size: Value| json!([{"name": "Keep a shelf", "aims": [1], "size": size, "hiddenBy": "It is not listed."}]);
    let shapes = "one of `S`, `M`, `L`, `XL`, or a mapping of `size`, `source` and `reach` as \
                  the intent's `size` takes";
    let mut too_large = sized();
    too_large["size"] = json!("XXL");
    for size in [json!("XXL"), too_large] {
        intent[0]["split"] = part(size);
        let refusal = refused(&yard, &intent, &["--send"]);
        says(&refusal, &["block `intent`, field `split.1.size`", shapes]);
        assert!(
            !refusal[0].contains("loft yard assembly size"),
            "{refusal:?}"
        );
    }
    let mut small = sized();
    small["size"] = json!("S");
    intent[0]["split"] = part(small);
    yard.write("s1", &intent.to_string(), &["--send"]);
    let read = yard.read("s1", &[]);
    let body = &crate::common::yard::block(&read, "intent")["version"]["body"];
    assert_eq!(body["split"][0]["size"], "S", "{body}");
}

#[test]
fn a_split_whose_waits_on_names_no_sub_assembly_before_it_is_refused_and_no_file_changes() {
    let yard = started();
    let mut intent: Value =
        serde_json::from_str(&gated("intent", "order", "intent-agreed")).unwrap();
    let waiting = |waits: Value| {
        json!([{"name": "Keep a shelf", "aims": [1], "size": "M", "waitsOn": waits,
                "hiddenBy": "It is not listed."}])
    };
    for (waits, words) in [
        (
            json!([1]),
            "waits on 1, which is not before it in the split",
        ),
        (json!([2]), "waits on 2, which the split does not hold"),
    ] {
        intent[0]["split"] = waiting(waits);
        says(
            &refused(&yard, &intent, &["--send"]),
            &[
                "block `intent`, field `split`",
                "the sub-assembly 1 (\"Keep a shelf\")",
                words,
                "so that none waits on another in a circle",
            ],
        );
    }
}

#[test]
fn a_write_refused_as_stale_gives_each_block_of_an_assembly_with_the_fields_its_line_added() {
    let yard = planned(Yard::with_spec());
    let decision = json!([{"id": "link", "kind": "decision", "stage": "build", "title": "Link it",
                           "consequence": "No accounts.", "takenBy": "agent", "bearsOn": [SERVED]}]);
    yard.write("s1", &decision.to_string(), &[]);
    let mut batch: Vec<Value> = [
        gated("intent", "order", "intent-agreed"),
        json!([answering("spec")]).to_string(),
        gated("plan", "build", "plan-approved"),
        decision.to_string(),
    ]
    .iter()
    .flat_map(|batch| serde_json::from_str::<Vec<Value>>(batch).unwrap())
    .collect();
    batch.push(json!({"id": "build", "kind": "stage", "title": "build", "status": "active"}));
    let batch = Value::Array(batch).to_string();
    let output = yard.run_with(&["write", "--session", "s1", "--based-on", "0"], &batch);
    let refused = document("write", &output);
    assert_eq!(refused["errors"][0]["kind"], "stale", "{refused}");
    let body = |id: &str| {
        let stale = refused["stale"].as_array().unwrap().iter();
        stale
            .filter(|block| block["id"] == id)
            .map(|block| &block["version"]["body"])
            .next()
            .unwrap()
    };
    assert_eq!(body("intent")["aims"][0]["number"], 1);
    assert_eq!(body("spec")["answers"][0]["to"], 1);
    assert_eq!(body("plan")["gate"], "plan-approved");
    assert_eq!(body("work")["serves"], json!([SERVED]));
    assert_eq!(body("link")["bearsOn"], json!([SERVED]));
    assert_eq!(body("build")["station"], "build");
}
