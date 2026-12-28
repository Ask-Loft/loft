//! Yard Log's records as the commands' results give them: each Act with its time, revision and
//! actor; each block with its key, id, kind and current version, or every version; each answer
//! or outcome with who gave it, when and on which channel; a `loft` block's version with its
//! view, what the agent asked for, where and when the report was computed, and the report as
//! `loft` gave it, or, in a read without `--reports`, its size and the number of items of each
//! list it counts. A field a record does not have is left out rather than given as null.

use serde_json::{Map, Value, json};
use yardlog::assembly::titles;
use yardlog::log::{Arrival, Block, Comment, Given, Response, Version};
use yardlog::record::answer::Answer;
use yardlog::record::body::{
    BaseMove, Body, Choice, Gap, Issue, Loft, Reason, Recorded, TakenBy, TouchedNode,
};
use yardlog::{Act, Actor, BlockKey, YardLog, query};

use super::{put, render_spec_diff};

/// An actor: an agent by its host and session and, for a subagent, its id and type; or the
/// person by name and email.
pub fn actor(actor: &Actor) -> Value {
    match actor {
        Actor::Agent(agent) => {
            let mut fields = json!({ "host": agent.host, "session": agent.session });
            if let Some(sub) = &agent.subagent {
                fields["agent"] = json!(sub.id);
                fields["agentType"] = json!(sub.kind);
            }
            fields
        }
        Actor::Person { name, email } => json!({ "name": name, "email": email }),
    }
}

pub fn act(act: &Act) -> Value {
    json!({
        "at": act.at.to_string(),
        "revision": act.revision,
        "by": actor(&act.actor),
    })
}

fn text(value: Option<&String>) -> Option<Value> {
    value.map(|text| json!(text))
}

fn arrived(fields: &mut Map<String, Value>, arrival: Option<Arrival>) {
    if let Some(Arrival::At(revision)) = arrival {
        fields.insert("arrived".to_owned(), json!(revision));
    }
}

/// One version: its key, number, Act and its kind's fields.
pub fn version(block: &Block, version: &Version) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(version.key.to_string()));
    fields.insert("number".to_owned(), json!(block.number_of(version)));
    fields.insert("act".to_owned(), act(&version.act));
    arrived(&mut fields, version.arrived);
    put(
        &mut fields,
        "cycle",
        version.cycle.map(|cycle| json!(cycle.to_string())),
    );
    fields.insert("body".to_owned(), body(&version.body));
    Value::Object(fields)
}

/// A version's fields for its kind.
pub fn body(body: &Body) -> Value {
    let mut fields = Map::new();
    match body {
        Body::Stage(stage) => {
            fields.insert("title".to_owned(), json!(titles::of_stage(stage)));
            put(&mut fields, "goal", text(stage.goal.as_ref()));
            fields.insert("status".to_owned(), json!(stage.status.as_str()));
        }
        Body::Note(note) => {
            put(&mut fields, "title", text(note.title.as_ref()));
            fields.insert("markdown".to_owned(), json!(note.markdown));
            put(
                &mut fields,
                "tone",
                note.tone.map(|tone| json!(tone.as_str())),
            );
            fields.insert("folded".to_owned(), json!(note.folded));
        }
        Body::Question(question) => {
            fields.insert("prompt".to_owned(), json!(question.prompt));
            fields.insert("header".to_owned(), json!(question.header));
            put(&mut fields, "context", text(question.context.as_ref()));
            let options: Vec<Value> = question.options.iter().map(choice).collect();
            fields.insert("options".to_owned(), Value::Array(options));
            fields.insert("multiple".to_owned(), json!(question.multiple));
            fields.insert("ownWords".to_owned(), json!(question.own_words));
        }
        Body::Approval(approval) => {
            fields.insert("title".to_owned(), json!(approval.title));
            // A spec diff's answer stands in place of its words.
            if !approval.markdown.is_empty() || approval.answer == Answer::default() {
                fields.insert("markdown".to_owned(), json!(approval.markdown));
            }
        }
        Body::Decision(decision) => {
            fields.insert("title".to_owned(), json!(decision.title));
            fields.insert("consequence".to_owned(), json!(decision.consequence));
            put(
                &mut fields,
                "question",
                decision.question.map(|key| json!(key.to_string())),
            );
        }
        Body::Task(task) => {
            put(
                &mut fields,
                "assignee",
                task.assignee
                    .as_ref()
                    .map(|agent| actor(&Actor::Agent(agent.clone()))),
            );
            fields.insert("title".to_owned(), json!(task.title));
            put(&mut fields, "detail", text(task.detail.as_ref()));
            fields.insert("state".to_owned(), json!(task.state.as_str()));
            put(&mut fields, "reason", text(task.reason.as_ref()));
            fields.insert("type".to_owned(), json!(task.kind.as_str()));
        }
        Body::Plan(plan) => {
            fields.insert("title".to_owned(), json!(plan.title));
            fields.insert("markdown".to_owned(), json!(plan.markdown));
            put(&mut fields, "path", text(plan.path.as_ref()));
            fields.insert("planMode".to_owned(), json!(plan.plan_mode));
            if plan.preapproves_spec_edits {
                fields.insert("preapprovesSpecEdits".to_owned(), json!(true));
            }
        }
        Body::Loft(loft) => return loft_body(loft),
    }
    assembly_fields(body, &mut fields);
    Value::Object(fields)
}

/// Adds to `fields` the fields `yardlog/3` gives `body` for an Assembly, where it has them.
fn assembly_fields(body: &Body, fields: &mut Map<String, Value>) {
    let keys =
        |keys: &[yardlog::Key]| json!(keys.iter().map(ToString::to_string).collect::<Vec<_>>());
    match body {
        Body::Stage(stage) => {
            put(
                fields,
                "station",
                stage.station.as_ref().map(|s| json!(s.as_str())),
            );
            if !stage.checks.is_empty() {
                fields.insert("checks".to_owned(), json!(stage.checks));
            }
        }
        Body::Approval(approval) => {
            put(
                fields,
                "gate",
                approval.gate.as_ref().map(|g| json!(g.as_str())),
            );
            fields.extend(render_spec_diff::document_fields(approval));
        }
        Body::Plan(plan) => put(
            fields,
            "gate",
            plan.gate.as_ref().map(|g| json!(g.as_str())),
        ),
        Body::Question(question) => {
            if !question.roles.is_empty() {
                fields.insert("roles".to_owned(), json!(question.roles));
            }
            put(fields, "issue", question.issue.as_ref().map(issue));
            put(
                fields,
                "baseMove",
                question.base_move.as_ref().map(base_move),
            );
            put(fields, "gap", question.gap.as_ref().map(gap));
        }
        Body::Decision(decision) => {
            put(fields, "takenBy", decision.taken_by.as_ref().map(taken_by));
            if !decision.bears_on.is_empty() {
                fields.insert("bearsOn".to_owned(), keys(&decision.bears_on));
            }
        }
        Body::Task(task) => {
            if !task.serves.is_empty() {
                fields.insert("serves".to_owned(), keys(&task.serves));
            }
            put(
                fields,
                "closes",
                task.closes.map(|key| json!(key.to_string())),
            );
            put(fields, "commit", text(task.commit.as_ref()));
            if let Some(sub) = &task.sub_assembly {
                fields.insert("subAssembly".to_owned(), json!(sub.number));
                if let Some(started) = &sub.started {
                    fields.insert("subAssemblyKey".to_owned(), json!(started.key.to_string()));
                    fields.insert("subAssemblyBranch".to_owned(), json!(started.branch));
                }
            }
        }
        Body::Note(_) | Body::Loft(_) => {}
    }
}

/// What the issue `issue` stands on.
pub fn issue(issue: &Issue) -> Value {
    match issue {
        Issue::Run(run) => json!({ "run": run.to_string() }),
        Issue::Finding { view, rule, node } => {
            let mut fields = json!({ "view": view.to_string(), "rule": rule });
            if let Some(node) = node {
                fields["node"] = json!(node.to_string());
            }
            fields
        }
        Issue::Review(words) => json!({ "review": words }),
    }
}

/// The move of the base a base-move question asks about (the Feature "Follow the base"): its
/// commit, whether the branch held it, and the files and the spec nodes it touched when the
/// question was sent.
fn base_move(moved: &BaseMove) -> Value {
    json!({
        "commit": moved.commit,
        "held": moved.held,
        "files": moved.touched.files,
        "nodes": nodes(&moved.touched.nodes),
    })
}

/// The gap a question raises in a main Assembly (the Feature "Raise a spec gap in the main"): the
/// sub-assembly that raised it, by its number, name and branch, and the nodes of its part it stands
/// on.
pub fn gap(gap: &Gap) -> Value {
    json!({
        "subAssembly": {
            "number": gap.sub.number,
            "name": gap.sub.name,
            "branch": gap.sub.branch,
        },
        "nodes": nodes(&gap.nodes),
    })
}

/// Spec nodes, each by its key, its kind and its name.
fn nodes(nodes: &[TouchedNode]) -> Vec<Value> {
    (nodes.iter())
        .map(|node| json!({ "key": node.key.to_string(), "kind": node.kind, "name": node.name }))
        .collect()
}

fn taken_by(taken: &TakenBy) -> Value {
    match taken {
        TakenBy::Person { name, email } => json!({ "name": name, "email": email }),
        TakenBy::Agent { agent, model } => {
            let mut fields = actor(&Actor::Agent(agent.clone()));
            if let Some(model) = model {
                fields["model"] = json!(model);
            }
            fields
        }
    }
}

fn choice(choice: &Choice) -> Value {
    let mut fields = Map::new();
    fields.insert("label".to_owned(), json!(choice.label));
    put(&mut fields, "detail", text(choice.detail.as_ref()));
    fields.insert("recommended".to_owned(), json!(choice.recommended));
    Value::Object(fields)
}

/// An answer or an outcome, with who gave it, when, and on which channel.
pub fn response(response: &Response) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(response.key.to_string()));
    fields.insert("act".to_owned(), act(&response.act));
    fields.insert("channel".to_owned(), json!(response.channel.as_str()));
    arrived(&mut fields, response.arrived);
    match &response.given {
        Given::Answer {
            chosen,
            words,
            notes,
        } => {
            fields.insert("labels".to_owned(), json!(chosen));
            put(&mut fields, "words", text(words.as_ref()));
            put(&mut fields, "notes", text(notes.as_ref()));
        }
        Given::Outcome {
            verdict,
            reason,
            station,
        } => {
            fields.insert("verdict".to_owned(), json!(verdict.as_str()));
            put(&mut fields, "reason", text(reason.as_ref()));
            if let Some(station) = station {
                fields.insert("station".to_owned(), json!(station.as_str()));
            }
        }
    }
    Value::Object(fields)
}

/// The person's comment on a block: its key, who made it and when, the channel and its text.
pub fn comment(comment: &Comment) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(comment.key.to_string()));
    fields.insert("act".to_owned(), act(&comment.act));
    fields.insert("channel".to_owned(), json!(comment.channel.as_str()));
    arrived(&mut fields, comment.arrived);
    fields.insert("text".to_owned(), json!(comment.text));
    Value::Object(fields)
}

/// The person's comment `made` on `block`, as [`comment`] gives it, with the block's key and id.
pub fn comment_on(block: &Block, made: &Comment) -> Value {
    let mut fields = comment(made);
    fields["block"] = json!(block.key.to_string());
    fields["id"] = json!(block.id.to_string());
    fields
}

/// The blocks of `log` that `keys` name, each as [`block`] gives it with its current version,
/// in the order of `keys`.
pub fn blocks(log: &YardLog, keys: &[BlockKey]) -> Value {
    keys.iter()
        .filter_map(|key| log.block(*key))
        .map(|(file, found)| {
            let stage = (file.stage.key != found.key).then_some(&file.stage);
            block(log, found, stage, false)
        })
        .collect()
}

/// A block: its key, id, kind, stage, decision number, current version or every version, the
/// answer or outcome that counts, and a stage's or task's times and a stage's owner.
pub fn block(log: &YardLog, block: &Block, stage: Option<&Block>, every_version: bool) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(block.key.to_string()));
    fields.insert("id".to_owned(), json!(block.id.as_str()));
    fields.insert("kind".to_owned(), json!(block.kind.as_str()));
    put(
        &mut fields,
        "stage",
        stage.map(|stage| json!(stage.key.to_string())),
    );
    put(
        &mut fields,
        "number",
        block.number.map(|number| json!(number)),
    );
    fields.insert("version".to_owned(), version(block, block.current()));
    fields.insert("versionCount".to_owned(), json!(block.versions.len()));
    if every_version {
        let versions = block.ordered().into_iter().map(|v| version(block, v));
        fields.insert("versions".to_owned(), Value::Array(versions.collect()));
    }
    let counted = query::counted(log, block).map(response);
    let name = if block.kind == yardlog::record::body::Kind::Question {
        "answer"
    } else {
        "outcome"
    };
    put(&mut fields, name, counted);
    if every_version {
        let responses = block.ordered_responses().into_iter().map(response);
        fields.insert("responses".to_owned(), Value::Array(responses.collect()));
    }
    if !block.comments.is_empty() {
        let comments = block.ordered_comments().into_iter().map(comment);
        fields.insert("comments".to_owned(), Value::Array(comments.collect()));
    }
    times(&mut fields, block);
    if block.kind == yardlog::record::body::Kind::Task {
        let executions = query::executions(block).into_iter().map(execution);
        fields.insert("executions".to_owned(), Value::Array(executions.collect()));
    }
    fields.insert("reached".to_owned(), json!(block.reached()));
    Value::Object(fields)
}

/// An execution of a task: its times, its assignee and the agent that worked in it.
fn execution(span: query::Execution) -> Value {
    let mut fields = Map::new();
    let ended = span.ended.map(|ended| json!(ended.to_string()));
    let agent = |agent| actor(&Actor::Agent(agent));
    put(
        &mut fields,
        "started",
        Some(json!(span.started.to_string())),
    );
    put(&mut fields, "ended", ended);
    put(&mut fields, "assignee", span.assignee.map(agent));
    put(&mut fields, "by", span.by.map(agent));
    Value::Object(fields)
}

/// A stage's or task's times, and a stage's owner.
fn times(fields: &mut Map<String, Value>, block: &Block) {
    let times = query::times(block);
    let mut at = Map::new();
    put(
        &mut at,
        "listed",
        times.listed.map(|t| json!(t.to_string())),
    );
    put(
        &mut at,
        "started",
        times.started.map(|t| json!(t.to_string())),
    );
    put(&mut at, "ended", times.ended.map(|t| json!(t.to_string())));
    if !at.is_empty() {
        fields.insert("times".to_owned(), Value::Object(at));
    }
    if block.kind == yardlog::record::body::Kind::Stage {
        put(
            fields,
            "owner",
            query::owner(block).map(|agent| actor(&Actor::Agent(agent.clone()))),
        );
    }
}

fn loft_body(loft: &Loft) -> Value {
    let mut fields = Map::new();
    fields.insert("view".to_owned(), json!(loft.view.as_str()));
    put(&mut fields, "note", text(loft.note.as_ref()));
    put(&mut fields, "base", text(loft.base.as_ref()));
    put(&mut fields, "decision", text(loft.decision.as_ref()));
    let reasons: Vec<Value> = loft.reasons.iter().map(reason).collect();
    fields.insert("reasons".to_owned(), Value::Array(reasons));
    fields.insert("recorded".to_owned(), recorded(&loft.recorded));
    fields.insert("report".to_owned(), Value::from(&loft.report));
    Value::Object(fields)
}

fn reason(reason: &Reason) -> Value {
    json!({ "rule": reason.rule, "key": reason.key.to_string(), "reason": reason.reason })
}

fn recorded(recorded: &Recorded) -> Value {
    let mut fields = Map::new();
    put(&mut fields, "commit", text(recorded.commit.as_ref()));
    put(&mut fields, "branch", text(recorded.branch.as_ref()));
    fields.insert("dirty".to_owned(), json!(recorded.dirty));
    put(&mut fields, "stateRoot", text(recorded.state_root.as_ref()));
    fields.insert("loft".to_owned(), json!(recorded.loft));
    fields.insert("at".to_owned(), json!(recorded.at.to_string()));
    Value::Object(fields)
}

/// Gives each `loft` block's report in `stages`, in its current version and in each version
/// listed, by its size in bytes as JSON and the counts it keeps of its lists, in place of the
/// report itself.
pub fn without_reports(stages: &mut Value) {
    let blocks = stages
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|stage| stage["blocks"].as_array_mut())
        .flatten()
        .filter(|block| block["kind"] == "loft");
    for block in blocks {
        sized(block.get_mut("version"));
        let versions = block.get_mut("versions").and_then(Value::as_array_mut);
        for version in versions.into_iter().flatten() {
            sized(Some(version));
        }
    }
}

/// Gives the report of a version's body by its size, and by its counts where it keeps them.
fn sized(version: Option<&mut Value>) {
    let Some(fields) = version
        .and_then(|version| version.get_mut("body"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if let Some(report) = fields.remove("report") {
        let bytes = serde_json::to_vec(&report).map_or(0, |bytes| bytes.len());
        fields.insert("reportBytes".to_owned(), json!(bytes));
        if let Some(counts) = report.get("counts").and_then(Value::as_object) {
            let counts: Vec<Value> = counts
                .iter()
                .map(|(list, items)| json!({ "list": list, "items": items }))
                .collect();
            fields.insert("reportCounts".to_owned(), Value::Array(counts));
        }
    }
}
