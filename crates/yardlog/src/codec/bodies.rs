//! The fields of one version of a block, for each kind.

use loft_common::yaml::Out;

use super::acts::{Field, keys, optional, text, texts, token};
use super::reader::{Fields, Read, at};
use crate::record::answer::Answer;
use crate::record::body::{
    Approval, Body, Choice, Decision, Issue, Kind, Loft, Note, Plan, Question, Reason, Recorded,
    Stage, Status, SubAssembly, SubAssemblyLog, TakenBy, Task, TaskState, TaskType, Tone, View,
};
use crate::record::datum::Datum;
use crate::record::keys::{BlockKey, RunKey, YardLogKey};
use crate::record::line::{GateId, StationId};

fn flag(fields: &mut Vec<Field>, name: &'static str, value: bool) {
    if value {
        fields.push((name, Out::Plain("true".to_owned())));
    }
}

pub(super) fn write_body(body: &Body) -> Vec<Field> {
    let mut fields = Vec::new();
    match body {
        Body::Stage(stage) => {
            fields.push(("title", text(&stage.title)));
            optional(&mut fields, "goal", stage.goal.as_ref());
            fields.push(("status", token(&stage.status.as_str())));
            if let Some(station) = &stage.station {
                fields.push(("station", token(station)));
            }
            texts(&mut fields, "checks", &stage.checks);
        }
        Body::Note(note) => {
            optional(&mut fields, "title", note.title.as_ref());
            fields.push(("markdown", text(&note.markdown)));
            if let Some(tone) = note.tone {
                fields.push(("tone", token(&tone.as_str())));
            }
            flag(&mut fields, "folded", note.folded);
        }
        Body::Question(question) => write_question(&mut fields, question),
        Body::Approval(approval) => {
            fields.push(("title", text(&approval.title)));
            // Where the answer stands for the words, the file holds none.
            if !approval.markdown.is_empty() || approval.answer == Answer::default() {
                fields.push(("markdown", text(&approval.markdown)));
            }
            gate(&mut fields, approval.gate.as_ref());
            super::intent::write(&mut fields, &approval.intent);
            super::answer::write(&mut fields, &approval.answer);
        }
        Body::Decision(decision) => {
            fields.push(("title", text(&decision.title)));
            fields.push(("consequence", text(&decision.consequence)));
            if let Some(question) = decision.question {
                fields.push(("question", token(&question)));
            }
            if let Some(taken) = &decision.taken_by {
                fields.push(("takenBy", write_taken_by(taken)));
            }
            keys(&mut fields, "bearsOn", &decision.bears_on);
        }
        Body::Task(task) => {
            if let Some(agent) = &task.assignee {
                fields.push((
                    "assignee",
                    super::acts::write_actor(&crate::Actor::Agent(agent.clone())),
                ));
            }
            fields.push(("title", text(&task.title)));
            optional(&mut fields, "detail", task.detail.as_ref());
            fields.push(("state", token(&task.state.as_str())));
            optional(&mut fields, "reason", task.reason.as_ref());
            if task.kind != TaskType::Regular {
                fields.push(("type", token(&task.kind.as_str())));
            }
            keys(&mut fields, "serves", &task.serves);
            if let Some(issue) = task.closes {
                fields.push(("closes", token(&issue)));
            }
            optional(&mut fields, "commit", task.commit.as_ref());
            if let Some(sub) = &task.sub_assembly {
                write_sub_assembly(&mut fields, sub);
            }
        }
        Body::Plan(plan) => {
            fields.push(("title", text(&plan.title)));
            fields.push(("markdown", text(&plan.markdown)));
            optional(&mut fields, "path", plan.path.as_ref());
            flag(&mut fields, "planMode", plan.plan_mode);
            flag(
                &mut fields,
                "preapprovesSpecEdits",
                plan.preapproves_spec_edits,
            );
            gate(&mut fields, plan.gate.as_ref());
        }
        Body::Loft(loft) => write_loft(&mut fields, loft),
    }
    fields
}

fn write_question(fields: &mut Vec<Field>, question: &Question) {
    fields.push(("prompt", text(&question.prompt)));
    fields.push(("header", text(&question.header)));
    optional(fields, "context", question.context.as_ref());
    let options = question
        .options
        .iter()
        .map(|choice| {
            let mut option = vec![("label", text(&choice.label))];
            optional(&mut option, "detail", choice.detail.as_ref());
            flag(&mut option, "recommended", choice.recommended);
            Out::Mapping(option)
        })
        .collect();
    fields.push(("options", Out::Sequence(options)));
    flag(fields, "multiple", question.multiple);
    flag(fields, "ownWords", question.own_words);
    texts(fields, "roles", &question.roles);
    if let Some(issue) = &question.issue {
        let on = match issue {
            Issue::Run(run) => vec![("run", token(run))],
            Issue::Finding { view, rule, node } => {
                let mut on = vec![("view", token(view)), ("rule", token(rule))];
                if let Some(node) = node {
                    on.push(("node", token(node)));
                }
                on
            }
            Issue::Review(words) => vec![("review", text(words))],
        };
        fields.push(("issue", Out::Mapping(on)));
    }
}

/// The sub-assembly that works a task: its number, and, once it has started, its Yard Log's key
/// and its branch.
fn write_sub_assembly(fields: &mut Vec<Field>, sub: &SubAssembly) {
    fields.push(("subAssembly", Out::Integer(u64::from(sub.number))));
    if let Some(started) = &sub.started {
        fields.push(("subAssemblyKey", token(&started.key)));
        fields.push(("subAssemblyBranch", text(&started.branch)));
    }
}

fn read_sub_assembly(fields: &mut Fields<'_>) -> Read<Option<SubAssembly>> {
    let position = fields.position;
    let number = fields.optional_integer("subAssembly")?;
    let key = fields.get("subAssemblyKey").map(super::reader::key);
    let branch = fields.optional_text("subAssemblyBranch")?;
    let started = match (key.transpose()?, branch) {
        (Some(key), Some(branch)) => Some(SubAssemblyLog {
            key: YardLogKey::new(key),
            branch,
        }),
        (None, None) => None,
        _ => {
            return Err(at(
                position,
                "a started sub-assembly gives both `subAssemblyKey` and `subAssemblyBranch`",
            ));
        }
    };
    let Some(number) = number else {
        return match started {
            Some(_) => Err(at(position, "`subAssemblyKey` needs its `subAssembly`")),
            None => Ok(None),
        };
    };
    let number = u32::try_from(number)
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| at(position, format!("`{number}` is no sub-assembly's number")))?;
    Ok(Some(SubAssembly { number, started }))
}

fn gate(fields: &mut Vec<Field>, gate: Option<&GateId>) {
    if let Some(gate) = gate {
        fields.push(("gate", token(gate)));
    }
}

fn write_taken_by(taken: &TakenBy) -> Out {
    match taken {
        TakenBy::Person { name, email } => super::acts::write_actor(&crate::Actor::Person {
            name: name.clone(),
            email: email.clone(),
        }),
        TakenBy::Agent { agent, model } => {
            let Out::Mapping(mut fields) =
                super::acts::write_actor(&crate::Actor::Agent(agent.clone()))
            else {
                unreachable!("an agent is written as a mapping")
            };
            optional(&mut fields, "model", model.as_ref());
            Out::Mapping(fields)
        }
    }
}

fn read_taken_by(node: &loft_common::yaml::Node) -> Read<TakenBy> {
    let mut fields = Fields::of(node)?;
    let taken = if fields.get("name").is_some() {
        TakenBy::Person {
            name: fields.text("name")?,
            email: fields.text("email")?,
        }
    } else {
        let host = fields.text("host")?;
        let session = fields.text("session")?;
        let subagent = match fields.optional_text("agent")? {
            Some(id) => Some(crate::actor::act::Subagent {
                id,
                kind: fields.text("agentType")?,
            }),
            None => None,
        };
        TakenBy::Agent {
            agent: crate::Agent {
                host,
                session,
                subagent,
            },
            model: fields.optional_text("model")?,
        }
    };
    fields.finish()?;
    Ok(taken)
}

fn read_gate(fields: &mut Fields<'_>) -> Read<Option<GateId>> {
    fields.optional_id("gate", GateId::parse)
}

fn read_approval(fields: &mut Fields<'_>) -> Read<Approval> {
    let answer = super::answer::read(fields)?;
    let markdown = if answer == Answer::default() {
        fields.text("markdown")?
    } else {
        fields.optional_text("markdown")?.unwrap_or_default()
    };
    Ok(Approval {
        title: fields.text("title")?,
        markdown,
        gate: read_gate(fields)?,
        intent: super::intent::read(fields)?,
        answer,
    })
}

fn read_issue(node: &loft_common::yaml::Node) -> Read<Issue> {
    let mut fields = Fields::of(node)?;
    let issue = if let Some(run) = fields.get("run") {
        Issue::Run(RunKey::new(super::reader::key(run)?))
    } else if let Some(view) = fields.get("view") {
        Issue::Finding {
            view: BlockKey::new(super::reader::key(view)?),
            rule: fields.text("rule")?,
            node: fields.get("node").map(super::reader::key).transpose()?,
        }
    } else {
        Issue::Review(fields.text("review")?)
    };
    fields.finish()?;
    Ok(issue)
}

fn write_loft(fields: &mut Vec<Field>, loft: &Loft) {
    fields.push(("view", token(&loft.view.as_str())));
    optional(fields, "note", loft.note.as_ref());
    optional(fields, "base", loft.base.as_ref());
    optional(fields, "decision", loft.decision.as_ref());
    if !loft.reasons.is_empty() {
        let reasons = loft
            .reasons
            .iter()
            .map(|reason| {
                Out::Mapping(vec![
                    ("rule", token(&reason.rule)),
                    ("key", token(&reason.key)),
                    ("reason", text(&reason.reason)),
                ])
            })
            .collect();
        fields.push(("reasons", Out::Sequence(reasons)));
    }
    let recorded = &loft.recorded;
    let mut place = Vec::new();
    optional(&mut place, "commit", recorded.commit.as_ref());
    optional(&mut place, "branch", recorded.branch.as_ref());
    flag(&mut place, "dirty", recorded.dirty);
    optional(&mut place, "stateRoot", recorded.state_root.as_ref());
    place.push(("loft", token(&recorded.loft)));
    place.push(("at", token(&recorded.at)));
    fields.push(("recorded", Out::Mapping(place)));
    let json = serde_json::Value::from(&loft.report);
    let pretty = serde_json::to_string_pretty(&json).expect("a JSON value always writes");
    fields.push(("report", Out::Text(format!("{pretty}\n"))));
}

pub(super) fn read_body(kind: Kind, fields: &mut Fields<'_>) -> Read<Body> {
    Ok(match kind {
        Kind::Stage => Body::Stage(Stage {
            title: fields.text("title")?,
            goal: fields.optional_text("goal")?,
            status: fields.word("status", Status::parse)?,
            station: fields.optional_id("station", StationId::parse)?,
            checks: fields.texts("checks")?,
        }),
        Kind::Note => Body::Note(Note {
            title: fields.optional_text("title")?,
            markdown: fields.text("markdown")?,
            tone: fields.optional_word("tone", Tone::parse)?,
            folded: fields.flag("folded")?,
        }),
        Kind::Question => Body::Question(read_question(fields)?),
        Kind::Approval => Body::Approval(read_approval(fields)?),
        Kind::Decision => Body::Decision(Decision {
            title: fields.text("title")?,
            consequence: fields.text("consequence")?,
            question: match fields.get("question") {
                Some(node) => Some(BlockKey::new(super::reader::key(node)?)),
                None => None,
            },
            taken_by: fields.get("takenBy").map(read_taken_by).transpose()?,
            bears_on: fields.keys("bearsOn")?,
        }),
        Kind::Task => Body::Task(Task {
            assignee: fields
                .get("assignee")
                .map(|node| match super::acts::read_actor(node)? {
                    crate::Actor::Agent(agent)
                        if crate::actor::identity::is_host_id(&agent.host)
                            && crate::actor::identity::is_session_id(&agent.session)
                            && agent.subagent.as_ref().is_none_or(|sub| {
                                crate::actor::identity::is_session_id(&sub.id)
                                    && !sub.kind.trim().is_empty()
                            }) =>
                    {
                        Ok(agent)
                    }
                    _ => Err(super::reader::at(
                        node.position,
                        "assignee needs a valid agent identity",
                    )),
                })
                .transpose()?,
            title: fields.text("title")?,
            detail: fields.optional_text("detail")?,
            state: fields.word("state", TaskState::parse)?,
            reason: fields.optional_text("reason")?,
            kind: fields
                .optional_word("type", TaskType::parse)?
                .unwrap_or(TaskType::Regular),
            serves: fields.keys("serves")?,
            closes: fields
                .get("closes")
                .map(|node| super::reader::key(node).map(BlockKey::new))
                .transpose()?,
            commit: fields.optional_text("commit")?,
            sub_assembly: read_sub_assembly(fields)?,
        }),
        Kind::Plan => Body::Plan(Plan {
            title: fields.text("title")?,
            markdown: fields.text("markdown")?,
            path: fields.optional_text("path")?,
            plan_mode: fields.flag("planMode")?,
            preapproves_spec_edits: fields.flag("preapprovesSpecEdits")?,
            gate: read_gate(fields)?,
        }),
        Kind::Loft => Body::Loft(Box::new(read_loft(fields)?)),
    })
}

fn read_question(fields: &mut Fields<'_>) -> Read<Question> {
    let prompt = fields.text("prompt")?;
    let header = fields.text("header")?;
    let context = fields.optional_text("context")?;
    let mut options = Vec::new();
    for node in fields.list("options")? {
        let mut option = Fields::of(node)?;
        options.push(Choice {
            label: option.text("label")?,
            detail: option.optional_text("detail")?,
            recommended: option.flag("recommended")?,
        });
        option.finish()?;
    }
    Ok(Question {
        prompt,
        header,
        context,
        options,
        multiple: fields.flag("multiple")?,
        own_words: fields.flag("ownWords")?,
        roles: fields.texts("roles")?,
        issue: fields.get("issue").map(read_issue).transpose()?,
    })
}

fn read_loft(fields: &mut Fields<'_>) -> Read<Loft> {
    let view = fields.word("view", View::parse)?;
    let note = fields.optional_text("note")?;
    let base = fields.optional_text("base")?;
    let decision = fields.optional_text("decision")?;
    let mut reasons = Vec::new();
    for node in fields.list("reasons")? {
        let mut entry = Fields::of(node)?;
        reasons.push(Reason {
            rule: entry.text("rule")?,
            key: entry.key("key")?,
            reason: entry.text("reason")?,
        });
        entry.finish()?;
    }
    let mut place = Fields::of(fields.required("recorded")?)?;
    let recorded = Recorded {
        commit: place.optional_text("commit")?,
        branch: place.optional_text("branch")?,
        dirty: place.flag("dirty")?,
        state_root: place.optional_text("stateRoot")?,
        loft: place.text("loft")?,
        at: place.time("at")?,
    };
    place.finish()?;
    let written = fields.required("report")?;
    let json: serde_json::Value = serde_json::from_str(&super::reader::scalar(written)?)
        .map_err(|error| at(written.position, format!("the report is not JSON: {error}")))?;
    Ok(Loft {
        view,
        note,
        base,
        decision,
        reasons,
        recorded,
        report: Datum::from(&json),
    })
}
