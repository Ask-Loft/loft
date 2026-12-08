//! The root's `assembly` section: the Assembly's name and line, its cycles, pauses, returns,
//! pins and pull requests, and its drop or its merge.

mod read;

use loft_common::yaml::Out;

pub(super) use self::read::read;
use super::acts::{Field, optional, text, token, write_act, write_actor};
use crate::actor::act::Actor;
use crate::record::assembly::{
    Assembly, Commit, Cycle, CycleEnd, Deed, Ending, Pause, Pin, PullRequest, Return,
};
use crate::record::line::{Line, StationGate};

pub(super) fn write(assembly: &Assembly) -> Out {
    let mut fields: Vec<Field> = vec![
        ("name", text(&assembly.name)),
        ("line", line(&assembly.line)),
    ];
    if let Some(parent) = &assembly.parent {
        fields.push((
            "parent",
            Out::Mapping(vec![
                ("key", token(&parent.key)),
                ("openedBy", token(&parent.opened_by)),
            ]),
        ));
    }
    let mut list = |name, items: Vec<Out>| {
        if !items.is_empty() {
            fields.push((name, Out::Sequence(items)));
        }
    };
    list("children", assembly.children.iter().map(token).collect());
    list("cycles", assembly.cycles.iter().map(cycle).collect());
    list("pauses", assembly.pauses.iter().map(pause).collect());
    list(
        "returns",
        assembly.returns.iter().map(write_return).collect(),
    );
    list("pins", assembly.pins.iter().map(pin).collect());
    list("pulls", assembly.pulls.iter().map(pull).collect());
    if let Some(dropped) = &assembly.dropped {
        let mut drop = write_act(&dropped.act, None);
        drop.push(("reason", text(&dropped.reason)));
        optional(&mut drop, "head", dropped.head.as_ref());
        fields.push(("dropped", Out::Mapping(drop)));
    }
    if let Some(merged) = &assembly.merged {
        let mut merge = write_act(&merged.act, None);
        merge.push(("commit", token(&merged.commit)));
        if let Some(when) = merged.at {
            merge.push(("mergedAt", token(&when)));
        }
        fields.push(("merged", Out::Mapping(merge)));
    }
    Out::Mapping(fields)
}

fn line(line: &Line) -> Out {
    let stations = line
        .stations
        .iter()
        .map(|station| {
            let mut fields = vec![("id", token(&station.id)), ("title", text(&station.title))];
            match &station.gate {
                Some(StationGate::Ends(gate)) => fields.push(("ends", token(gate))),
                Some(StationGate::Opens(gate)) => fields.push(("opens", token(gate))),
                None => {}
            }
            if !station.roles.is_empty() {
                let roles = station.roles.iter().map(|role| text(role)).collect();
                fields.push(("roles", Out::Sequence(roles)));
            }
            Out::Mapping(fields)
        })
        .collect();
    Out::Mapping(vec![
        ("name", token(&line.name)),
        ("stations", Out::Sequence(stations)),
    ])
}

fn deed(deed: &Deed) -> Vec<Field> {
    let mut fields = write_act(&deed.act, None);
    if let Some(channel) = deed.channel {
        fields.push(("channel", token(&channel.as_str())));
    }
    if let Some(agent) = &deed.recorder {
        fields.push(("recordedBy", write_actor(&Actor::Agent(agent.clone()))));
    }
    fields
}

fn cycle(cycle: &Cycle) -> Out {
    let mut fields = vec![
        ("key", token(&cycle.key)),
        ("station", token(&cycle.station)),
    ];
    fields.extend(write_act(&cycle.act, None));
    optional(&mut fields, "head", cycle.head.as_ref());
    if let Some(end) = &cycle.end {
        fields.push(("end", cycle_end(end)));
    }
    Out::Mapping(fields)
}

fn cycle_end(end: &CycleEnd) -> Out {
    let mut fields = vec![("how", token(&end.how.as_str()))];
    match &end.how {
        Ending::Gate { gate, approval } => {
            fields.push(("gate", token(gate)));
            fields.push(("approval", token(approval)));
        }
        Ending::Stage(stage) => fields.push(("stage", token(stage))),
        Ending::Returned(ret) => fields.push(("return", token(ret))),
        Ending::Dropped | Ending::Merged => {}
    }
    fields.extend(write_act(&end.act, None));
    optional(&mut fields, "head", end.head.as_ref());
    if !end.commits.is_empty() {
        let commits = end.commits.iter().map(commit).collect();
        fields.push(("commits", Out::Sequence(commits)));
    }
    Out::Mapping(fields)
}

fn commit(commit: &Commit) -> Out {
    let mut fields = vec![
        ("hash", token(&commit.hash)),
        ("subject", text(&commit.subject)),
        ("author", text(&commit.author)),
        ("at", token(&commit.at)),
    ];
    if !commit.files.is_empty() {
        let files = commit
            .files
            .iter()
            .map(|file| {
                Out::Mapping(vec![
                    ("path", text(&file.path)),
                    ("added", Out::Integer(file.added)),
                    ("removed", Out::Integer(file.removed)),
                ])
            })
            .collect();
        fields.push(("files", Out::Sequence(files)));
    }
    Out::Mapping(fields)
}

fn pause(pause: &Pause) -> Out {
    let mut fields = vec![
        ("key", token(&pause.key)),
        ("cause", token(&pause.cause.as_str())),
    ];
    fields.extend(deed(&pause.deed));
    if let Some(since) = pause.since {
        fields.push(("since", token(&since)));
    }
    optional(&mut fields, "reason", pause.reason.as_ref());
    optional(&mut fields, "head", pause.head.as_ref());
    if let Some(resume) = &pause.resumed {
        let mut resumed = deed(&resume.deed);
        optional(&mut resumed, "model", resume.model.as_ref());
        fields.push(("resumed", Out::Mapping(resumed)));
    }
    Out::Mapping(fields)
}

fn write_return(ret: &Return) -> Out {
    let mut fields = vec![("key", token(&ret.key))];
    fields.extend(deed(&ret.deed));
    fields.push(("from", token(&ret.from)));
    fields.push(("to", token(&ret.to)));
    fields.push(("reason", text(&ret.reason)));
    if let Some(rejection) = ret.rejection {
        fields.push(("rejection", token(&rejection)));
    }
    if !ret.issues.is_empty() {
        fields.push((
            "issues",
            Out::Sequence(ret.issues.iter().map(token).collect()),
        ));
    }
    Out::Mapping(fields)
}

fn pin(pin: &Pin) -> Out {
    let mut fields = write_act(&pin.act, None);
    fields.push(("view", token(&pin.view)));
    fields.push(("stateRoot", token(&pin.state_root)));
    optional(&mut fields, "commit", pin.commit.as_ref());
    Out::Mapping(fields)
}

fn pull(pull: &PullRequest) -> Out {
    let mut fields = vec![("key", token(&pull.key))];
    fields.extend(write_act(&pull.act, None));
    fields.push(("request", token(&pull.request)));
    fields.push(("url", text(&pull.url)));
    fields.push(("number", Out::Integer(pull.number)));
    fields.push(("state", text(&pull.state)));
    optional(&mut fields, "commit", pull.commit.as_ref());
    Out::Mapping(fields)
}
