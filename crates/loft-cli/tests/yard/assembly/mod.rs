//! An Assembly through the `loft yard assembly` commands: started on a branch of its own, and read
//! back with where it stands.

pub mod checks;
pub mod endings;
mod gates;
mod guidance;
mod hold;
mod listed;
mod on_page;
mod qa;
mod records;
mod skill;
mod specify;
mod start;
mod station_briefs;
mod stopping;

use std::process::Output;

use serde_json::{Value, json};
use software_plant::git::{Changed, Made};

use crate::common::yard::{Yard, document};

/// The commit checked out when the Assembly starts.
pub const STARTED: &str = "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0";

/// A question of Intent, sent to the person.
pub const ASK_AT_ORDER: &str = r#"[
  {"id": "q1", "kind": "question", "stage": "order", "prompt": "Which shelf?", "header": "Shelf",
   "options": [{"label": "Top"}, {"label": "Bottom"}]}
]"#;

/// Starts an Assembly as session `s1`'s main agent, with `extra` arguments.
pub fn start(yard: &Yard, extra: &[&str]) -> (Output, Value) {
    let mut args = vec!["assembly", "start", "--session", "s1"];
    args.extend_from_slice(extra);
    let output = yard.run(&args);
    let started = document("assembly-start", &output);
    (output, started)
}

/// The branch's head moved to `commit`, made at `at` seconds with `subject`, changing `path`.
pub fn commit(yard: &mut Yard, commit: &str, at: u64, subject: &str, path: &str) {
    yard.git = yard.git.clone().made(Made {
        commit: commit.to_owned(),
        author: "Ada Reader".to_owned(),
        email: "ada@example.com".to_owned(),
        at,
        subject: subject.to_owned(),
        changed: vec![Changed {
            path: path.to_owned(),
            added: Some(3),
            removed: Some(1),
        }],
    });
}

/// An Assembly started in `yard` as session `s1`'s main agent while the branch's head was
/// [`STARTED`].
pub fn started_with(mut yard: Yard) -> Yard {
    commit(&mut yard, STARTED, 1_700_000_000, "start", "README.md");
    let (output, started) = start(&yard, &[]);
    assert!(output.status.success(), "{started}");
    yard
}

/// [`started_with`] in an empty repository.
pub fn started() -> Yard {
    started_with(Yard::new())
}

/// The criterion of the Reading List that the task [`work`] builds.
pub const SERVED: &str = "00000000-0000-4000-8000-000000000036";

/// The one task of the plan the tests build, `work`, in the state `state`.
pub fn work(state: &str) -> Value {
    json!({"id": "work", "kind": "task", "stage": "build", "title": "Build it", "state": state,
           "serves": [SERVED]})
}

/// The Product of the specification of [`Yard::with_spec`].
pub const READING_LIST: &str = "00000000-0000-4000-8000-00000000000a";

/// The one aim of an intent, with its reason.
pub fn aims() -> Value {
    json!([{"aim": "A reader keeps a shelf.", "because": "Readers lose what they mean to read."}])
}

/// The size of an intent's work, `L`, as its reach gives it.
pub fn sized() -> Value {
    json!({"size": "L", "source": "reach",
           "reach": {"features": 6, "requirements": 20, "criteria": 40, "parts": 3,
                     "tasks": 12}})
}

/// The batch that writes the block serving `gate` at `stage` with the id `id`, and the plan's
/// task, [`work`], where it is the plan; an intent holds [`aims`] and its size, [`sized`].
pub fn gated(id: &str, stage: &str, gate: &str) -> String {
    let block = |kind: &str| {
        let mut block = json!({"id": id, "kind": kind, "stage": stage, "title": id,
                               "markdown": "Agreed.", "gate": gate});
        if gate == "intent-agreed" {
            block["aims"] = aims();
            block["size"] = sized();
        }
        block
    };
    let batch = if gate == "plan-approved" {
        json!([block("plan"), work("open")])
    } else {
        json!([block("approval")])
    };
    batch.to_string()
}

/// The approval `id` that serves spec approved, its answer naming the Reading List and its
/// decision as what meets the one aim of the intent.
pub fn answering(id: &str) -> Value {
    json!({"id": id, "kind": "approval", "stage": "specify", "title": id, "gate": "spec-approved",
           "answers": [{"to": 1, "metBy": [READING_LIST, specify::STORE_A_SHELF_KEY]}]})
}

/// The batch that records the `spec-change` view `view` at Specify and then writes the approval
/// `id` serving spec approved after it.
pub fn specified(view: &str, id: &str) -> String {
    json!([
        {"id": view, "kind": "loft", "stage": "specify", "view": "spec-change"},
        answering(id)
    ])
    .to_string()
}

/// The person approves `block` in the terminal.
pub fn approve(yard: &Yard, block: &str) {
    let answers = json!([{ "block": block, "verdict": "approved" }]).to_string();
    let answered = yard.answer("s1", &answers);
    assert_eq!(answered["outcome"], "answered", "{answered}");
}

/// The batch that finishes the stage `from` and makes `to` active, the plan's task, [`work`], done
/// where it leaves Build for QA.
pub fn moving(from: &str, to: &str) -> String {
    let mut batch = vec![
        json!({"id": from, "kind": "stage", "title": from, "status": "done"}),
        json!({"id": to, "kind": "stage", "title": to, "status": "active"}),
    ];
    if (from, to) == ("build", "qa") {
        batch.push(work("done"));
    }
    Value::Array(batch).to_string()
}

/// The check QA declares.
pub const CHECK: &str = "cargo nextest run";

/// Shows at QA, whose agent is session `s1`'s, that the work is ready to ship: its check declared
/// and passed, and the proof of its criteria, `proof`, recorded.
pub fn prove(yard: &Yard) {
    checked(yard);
    proved(yard, "proof");
}

/// Declares [`CHECK`] at QA, whose agent is session `s1`'s, and passes it.
pub fn checked(yard: &Yard) {
    let declared = json!([{"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                           "checks": [CHECK]}]);
    let written = yard.write("s1", &declared.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    checks::check(yard, CHECK, "0");
}

/// Records at QA the `trace` view `id`, its proof.
pub fn proved(yard: &Yard, id: &str) {
    let view = json!([{"id": id, "kind": "loft", "stage": "qa", "view": "trace"}]);
    let written = yard.write("s1", &view.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// The Assembly as session `s1`'s read gives it.
pub fn assembly(yard: &Yard) -> Value {
    yard.read("s1", &[])["yardLog"]["assembly"].clone()
}

/// Each gate of a read's Assembly, with where it stands.
pub fn gate_states(assembly: &Value) -> Vec<(String, String)> {
    assembly["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gate| {
            (
                gate["id"].as_str().unwrap().to_owned(),
                gate["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// An Assembly started in `yard` whose intent the person agreed, its agent at Specify.
pub fn specifying(yard: Yard) -> Yard {
    let yard = started_with(yard);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    let moved = yard.write("s1", &moving("order", "specify"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// An Assembly started in `yard`, which holds a specification, whose spec diff the person
/// approved, its agent at Build with the stage `build` active.
pub fn building(yard: Yard) -> Yard {
    let yard = specifying(yard);
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// [`building`], with the plan of Build, `plan`, approved by the person.
pub fn planned(yard: Yard) -> Yard {
    let yard = building(yard);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    yard
}
