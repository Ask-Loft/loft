//! An Assembly's Yard Log as the library keeps it: started on its line, written with the fields
//! `yardlog/3` adds, held to the rules of its stations, read back from its files and merged.

mod checks;
pub mod cycles;
mod documents;
mod endings;
mod figures;
pub mod files;
mod gates;
mod guards;
mod line;
mod merge;
mod pause;
mod refusals;
mod start;
mod tasks;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use yardlog::actor::act::Channel;
use yardlog::assembly::base_move::BaseFacts;
use yardlog::codec::ROOT;
use yardlog::log::Given;
use yardlog::query;
use yardlog::record::body::{Body, Status, Verdict};
use yardlog::record::keys::{BlockKey, RunKey};
use yardlog::record::line::StationId;
use yardlog::write::back::{Back, back};
use yardlog::write::respond::{self, Reply};
use yardlog::write::runs;
use yardlog::write::start::{Start, start};
use yardlog::write::{Context, Facts, Refusal, Written};
use yardlog::{Agent, YardLog};

use crate::common::{at, context, handle, inputs, main_agent, person, recorded};

/// The status of the stage `id` of `log`, and the agent that last made it active.
pub fn stage_of(log: &YardLog, id: &str) -> (Status, Option<Agent>) {
    let block = log.find(&handle(id)).unwrap();
    let Body::Stage(stage) = &block.current().body else {
        panic!("not a stage: {id}")
    };
    (stage.status, query::owner(block).cloned())
}

/// `log` written to its files and read back from them.
pub fn read_back(log: &YardLog) -> YardLog {
    let files: BTreeMap<String, String> = log.files().into_iter().collect();
    YardLog::read(files[ROOT].as_bytes(), |name| {
        files.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap()
}

/// The Assembly started on `feat/shelf` by the main agent, its head at `c0`.
pub fn started() -> YardLog {
    start(&Start {
        branch: "feat/shelf".to_owned(),
        base: "develop".to_owned(),
        name: Some("A shelf for books".to_owned()),
        at: at(0),
        agent: main_agent(),
        head: Some("c0".to_owned()),
    })
    .unwrap()
    .0
}

/// The state root of the tree's specification, as [`recorded`] records it for each view.
pub const STATE_ROOT: &str = "d9cb9f74";

/// The facts a write to an Assembly is given: the person, the model, the head and the tree's
/// state root, which every view records.
pub fn facts() -> Facts {
    Facts {
        person: Some(("Ada".to_owned(), "ada@example.com".to_owned())),
        model: Some("claude-opus-5-5".to_owned()),
        head: Some("c1".to_owned()),
        commits: Vec::new(),
        state_root: Some(STATE_ROOT.to_owned()),
        mirrored: false,
        part: None,
        base: BaseFacts::default(),
        subs_at: BTreeMap::new(),
    }
}

pub fn try_write(log: &mut YardLog, batch: &Value, context: &Context) -> Result<Written, Refusal> {
    try_write_given(log, batch, context, &facts())
}

/// Writes `batch` as [`try_write`] does, given `facts`.
pub fn try_write_given(
    log: &mut YardLog,
    batch: &Value,
    context: &Context,
    facts: &Facts,
) -> Result<Written, Refusal> {
    let inputs = inputs(batch);
    let reports = inputs
        .iter()
        .map(|input| (input.id.clone(), Ok(recorded())))
        .collect();
    yardlog::write::write_with(log, &inputs, context, &reports, facts)
}

pub fn write(log: &mut YardLog, batch: &Value, context: &Context) -> Written {
    try_write(log, batch, context).unwrap_or_else(|refusal| panic!("{refusal}: {refusal:?}"))
}

/// Writes `batch` as the main agent at `seconds` and sends it for the person's answers.
pub fn send(log: &mut YardLog, batch: &Value, seconds: u64) {
    let context = Context {
        send: true,
        ..context(&main_agent(), seconds)
    };
    write(log, batch, &context);
}

/// The person decides the block `id` on the page at `seconds`, with the facts given.
pub fn decide(log: &mut YardLog, id: &str, verdict: Verdict, seconds: u64, facts: &Facts) {
    let block = log.find(&handle(id)).unwrap().key;
    let reply = match verdict {
        Verdict::Approved => approval(block),
        Verdict::Rejected => rejection(block, None, Some("Not yet.")),
    };
    respond::answer_with(log, &[reply], &person(Channel::Page, seconds), facts).unwrap();
}

/// The person's approval of the block `block`.
pub fn approval(block: BlockKey) -> Reply {
    Reply {
        block,
        given: Given::Outcome {
            verdict: Verdict::Approved,
            reason: None,
            station: None,
        },
    }
}

/// The person's rejection of the block `block`, naming the station `to` with `reason`.
pub fn rejection(block: BlockKey, to: Option<&str>, reason: Option<&str>) -> Reply {
    Reply {
        block,
        given: Given::Outcome {
            verdict: Verdict::Rejected,
            reason: reason.map(str::to_owned),
            station: to.map(|to| StationId::parse(to).unwrap()),
        },
    }
}

/// The size of an intent's work, `L`, as its reach gives it.
pub fn sized() -> Value {
    json!({"size": "L", "source": "reach",
           "reach": {"features": 6, "requirements": 20, "criteria": 40, "parts": 3,
                     "tasks": 12}})
}

/// The approval `id` of the stage `stage`, serving `gate`, its Markdown `markdown`; an intent has
/// one aim and its size, and a spec diff answers it with [`NODE`] in place of the Markdown.
pub fn gated(id: &str, stage: &str, gate: &str, markdown: &str) -> Value {
    let kind = if gate == "plan-approved" {
        "plan"
    } else {
        "approval"
    };
    let mut block = json!({"id": id, "kind": kind, "stage": stage, "title": id,
                           "markdown": markdown, "gate": gate});
    if gate == "intent-agreed" {
        block["aims"] = json!([{"aim": "A shelf holds the books.",
                                "because": "Books on the floor get wet."}]);
        block["size"] = sized();
    }
    if gate == "spec-approved" {
        block["markdown"] = Value::Null;
        block["answers"] = json!([{"to": 1, "metBy": [NODE]}]);
    }
    block
}

/// The `spec-change` view `id` at the stage `stage`.
pub fn view(id: &str, stage: &str) -> Value {
    json!({"id": id, "kind": "loft", "stage": stage, "view": "spec-change"})
}

/// A node of the specification that a task serves or a decision bears on.
pub const NODE: &str = "01a1646f-546d-7042-befd-ea4a4433bbd3";

/// The one task of the plan the tests build, `work`, in the state `state`.
pub fn work(state: &str) -> Value {
    json!({"id": "work", "kind": "task", "stage": "build", "title": "Build the shelf",
           "state": state, "serves": [NODE]})
}

/// Sends the block serving `gate` at the stage `stage`, after a `spec-change` view where it
/// serves spec approved and with its task where it is the plan, and has the person approve it.
pub fn pass(log: &mut YardLog, stage: &str, gate: &str, seconds: u64) {
    let approval = gated(gate, stage, gate, "Agreed.");
    let batch = match gate {
        "spec-approved" => json!([view("spec-view", stage), approval]),
        "plan-approved" => json!([approval, work("open")]),
        _ => json!([approval]),
    };
    send(log, &batch, seconds);
    decide(log, gate, Verdict::Approved, seconds + 1, &facts());
}

/// The batch in which the main agent finishes the stage `from` and makes the stage `to` active,
/// its task done where it leaves Build for QA.
pub fn moving(from: &str, to: &str) -> Value {
    let mut batch = vec![
        json!({"id": from, "kind": "stage", "title": from, "status": "done"}),
        json!({"id": to, "kind": "stage", "title": to, "status": "active"}),
    ];
    if (from, to) == ("build", "qa") {
        batch.push(work("done"));
    }
    Value::Array(batch)
}

/// The check QA declares.
pub const CHECK: &str = "cargo nextest run";

/// The run of [`CHECK`] that `agent` starts at `seconds`.
pub fn begun(log: &mut YardLog, agent: &Agent, seconds: u64) -> RunKey {
    let started = runs::start(log, agent, |check| check == CHECK, at(seconds)).unwrap();
    assert_eq!(started.runs.len(), 1);
    started.runs[0].0
}

/// Shows at QA from `seconds` that the work is ready to ship: its check declared and passed, and
/// the proof of its criteria recorded.
pub fn prove(log: &mut YardLog, seconds: u64) {
    let context = context(&main_agent(), seconds);
    let declared = json!([{"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                           "checks": [CHECK]}]);
    write(log, &declared, &context);
    let run = begun(log, &main_agent(), seconds);
    runs::end(log, &[run], (&main_agent(), at(seconds)), 0).unwrap();
    let proof = json!([{"id": "proof", "kind": "loft", "stage": "qa", "view": "trace"}]);
    write(log, &proof, &context);
}

/// The main agent finishes the stage `from` and makes the stage `to` active at `seconds`.
pub fn move_to(log: &mut YardLog, from: &str, to: &str, seconds: u64) {
    write(log, &moving(from, to), &context(&main_agent(), seconds));
}

/// The person's return to `to` with `reason`, recorded in the chat by the main agent at
/// `seconds`.
pub fn asked(to: &str, reason: &str, seconds: u64) -> Back {
    Back {
        to: to.to_owned(),
        reason: reason.to_owned(),
        at: at(seconds),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    }
}

/// The person sends `log`'s Assembly, at Build, back to Specify at 20 seconds, and approves the
/// specification again at 23, which starts a cycle of Build.
pub fn into_build_again(log: &mut YardLog) {
    back(log, &asked("specify", "More.", 20), &facts()).unwrap();
    let batch = json!([
        view("spec-view-again", "specify"),
        gated("spec-approved", "specify", "spec-approved", "Again.")
    ]);
    send(log, &batch, 22);
    decide(log, "spec-approved", Verdict::Approved, 23, &facts());
}

/// The messages of a refusal's faults, each with its field.
pub fn faults(refusal: &Refusal) -> Vec<(String, String)> {
    match refusal {
        Refusal::Faults(faults) => faults
            .iter()
            .map(|fault| (fault.field.clone(), fault.message.clone()))
            .collect(),
        other => panic!("not refused for faults: {other:?}"),
    }
}
