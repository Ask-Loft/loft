//! A stage's file, `<stage key>.yaml`: the stage's key, id and versions, then its blocks in
//! order, each with its versions, the person's answers or outcomes and their comments.

use loft_common::yaml::{Node, Out, Position};

use super::acts::{Field, read_act, read_arrival, text, token, write_act};
use super::bodies::{read_body, write_body};
use super::reader::{Fields, Read, at, each};
use crate::actor::act::Channel;
use crate::log::{Block, Comment, Given, Response, Run, RunEnd, StageFile, Version};
use crate::record::body::{Kind, Verdict};
use crate::record::keys::{BlockKey, CommentKey, CycleKey, Key, ResponseKey, RunKey, VersionKey};
use crate::record::line::StationId;

pub(super) fn write(file: &StageFile) -> Out {
    let mut fields = vec![
        ("key", token(&file.stage.key)),
        ("id", token(&file.stage.id)),
        ("versions", versions(&file.stage)),
    ];
    if !file.blocks.is_empty() {
        let blocks = file.blocks.iter().map(write_block).collect();
        fields.push(("blocks", Out::Sequence(blocks)));
    }
    if !file.runs.is_empty() {
        let runs = file.runs.iter().map(write_run).collect();
        fields.push(("runs", Out::Sequence(runs)));
    }
    Out::Mapping(fields)
}

fn write_run(run: &Run) -> Out {
    let mut fields: Vec<Field> = vec![("key", token(&run.key)), ("check", text(&run.check))];
    fields.extend(write_act(&run.act, None));
    if let Some(end) = &run.end {
        fields.push((
            "end",
            Out::Mapping(vec![
                ("at", token(&end.at)),
                ("exit", Out::Plain(end.exit.to_string())),
            ]),
        ));
    }
    if let Some(summary) = &run.summary {
        fields.push(("summary", text(summary)));
    }
    Out::Mapping(fields)
}

fn read_run(node: &Node) -> Read<Run> {
    let mut fields = Fields::of(node)?;
    let key = RunKey::new(fields.key("key")?);
    let check = fields.text("check")?;
    let act = read_act(&mut fields)?;
    let end = match fields.get("end") {
        Some(node) => {
            let mut entry = Fields::of(node)?;
            let when = entry.time("at")?;
            let found = entry.required("exit")?;
            let exit = super::reader::scalar(found)?
                .parse()
                .map_err(|_| at(found.position, "`exit` is a whole number"))?;
            entry.finish()?;
            Some(RunEnd { at: when, exit })
        }
        None => None,
    };
    let summary = fields.optional_text("summary")?;
    fields.finish()?;
    Ok(Run {
        key,
        check,
        act,
        end,
        summary,
    })
}

fn write_block(block: &Block) -> Out {
    let mut fields = vec![
        ("key", token(&block.key)),
        ("id", token(&block.id)),
        ("kind", token(&block.kind.as_str())),
    ];
    if let Some(number) = block.number {
        fields.push(("number", Out::Integer(u64::from(number))));
    }
    fields.push(("versions", versions(block)));
    if !block.responses.is_empty() {
        let responses = block.responses.iter().map(write_response).collect();
        fields.push(("responses", Out::Sequence(responses)));
    }
    if !block.comments.is_empty() {
        let comments = block.comments.iter().map(write_comment).collect();
        fields.push(("comments", Out::Sequence(comments)));
    }
    Out::Mapping(fields)
}

fn write_comment(comment: &Comment) -> Out {
    let mut fields: Vec<Field> = vec![("key", token(&comment.key))];
    fields.extend(write_act(&comment.act, comment.arrived));
    fields.push(("channel", token(&comment.channel.as_str())));
    fields.push(("text", text(&comment.text)));
    Out::Mapping(fields)
}

fn read_comment(node: &Node) -> Read<Comment> {
    let mut fields = Fields::of(node)?;
    let comment = Comment {
        key: CommentKey::new(fields.key("key")?),
        act: read_act(&mut fields)?,
        arrived: read_arrival(&mut fields)?,
        channel: fields.word("channel", Channel::parse)?,
        text: fields.text("text")?,
    };
    fields.finish()?;
    Ok(comment)
}

fn versions(block: &Block) -> Out {
    Out::Sequence(block.versions.iter().map(write_version).collect())
}

/// One version's record, as its stage's file holds it.
pub(crate) fn write_version(version: &Version) -> Out {
    let mut fields: Vec<Field> = vec![("key", token(&version.key))];
    fields.extend(write_act(&version.act, version.arrived));
    if let Some(cycle) = version.cycle {
        fields.push(("cycle", token(&cycle)));
    }
    if let Some(repeats) = version.repeats {
        fields.push(("repeats", token(&repeats)));
    }
    fields.extend(write_body(&version.body));
    Out::Mapping(fields)
}

fn write_response(response: &Response) -> Out {
    let mut fields: Vec<Field> = vec![("key", token(&response.key))];
    fields.extend(write_act(&response.act, response.arrived));
    fields.push(("channel", token(&response.channel.as_str())));
    match &response.given {
        Given::Answer {
            chosen,
            words,
            notes,
        } => {
            if !chosen.is_empty() {
                let labels = chosen.iter().map(|label| text(label)).collect();
                fields.push(("chosen", Out::Sequence(labels)));
            }
            if let Some(words) = words {
                fields.push(("words", text(words)));
            }
            if let Some(notes) = notes {
                fields.push(("notes", text(notes)));
            }
        }
        Given::Outcome {
            verdict,
            reason,
            station,
        } => {
            fields.push(("verdict", token(&verdict.as_str())));
            if let Some(reason) = reason {
                fields.push(("reason", text(reason)));
            }
            if let Some(station) = station {
                fields.push(("station", token(station)));
            }
        }
    }
    Out::Mapping(fields)
}

pub(super) fn read(node: &Node) -> Read<StageFile> {
    let mut fields = Fields::of(node)?;
    let key = BlockKey::new(fields.key("key")?);
    let id = fields.handle("id")?;
    let versions = read_versions(Kind::Stage, &mut fields)?;
    let blocks = each(fields.list("blocks")?, read_block)?;
    let runs = each(fields.list("runs")?, read_run)?;
    fields.finish()?;
    Ok(StageFile {
        stage: Block {
            key,
            id,
            kind: Kind::Stage,
            number: None,
            versions,
            responses: Vec::new(),
            comments: Vec::new(),
        },
        blocks,
        runs,
    })
}

fn read_block(node: &Node) -> Read<Block> {
    let mut fields = Fields::of(node)?;
    let key = BlockKey::new(fields.key("key")?);
    let id = fields.handle("id")?;
    let kind = fields.word("kind", Kind::parse)?;
    if kind == Kind::Stage {
        return Err(at(node.position, "a stage is not a block of another stage"));
    }
    let number = fields
        .optional_integer("number")?
        .map(|number| {
            u32::try_from(number).map_err(|_| at(node.position, "the number is too large"))
        })
        .transpose()?;
    let versions = read_versions(kind, &mut fields)?;
    let mut responses = Vec::new();
    for node in fields.list("responses")? {
        responses.push(read_response(kind, node)?);
    }
    let comments = each(fields.list("comments")?, read_comment)?;
    fields.finish()?;
    Ok(Block {
        key,
        id,
        kind,
        number,
        versions,
        responses,
        comments,
    })
}

fn read_versions(kind: Kind, fields: &mut Fields<'_>) -> Read<Vec<Version>> {
    let position = fields.position;
    let mut versions: Vec<Version> = Vec::new();
    let mut repeated = Vec::new();
    for node in fields.list("versions")? {
        let mut version = Fields::of(node)?;
        let key = VersionKey::new(version.key("key")?);
        // Only a task's version records a cycle or the version it repeats; on any other, `finish`
        // refuses the field.
        let (cycle, repeats) = match kind {
            Kind::Task => (
                optional_key(&mut version, "cycle")?,
                optional_key(&mut version, "repeats")?,
            ),
            _ => (None, None),
        };
        repeated.extend(repeats.map(|(position, other)| (position, key, VersionKey::new(other))));
        versions.push(Version {
            key,
            act: read_act(&mut version)?,
            arrived: read_arrival(&mut version)?,
            cycle: cycle.map(|(_, cycle)| CycleKey::new(cycle)),
            repeats: repeats.map(|(_, other)| VersionKey::new(other)),
            body: read_body(kind, &mut version)?,
        });
        version.finish()?;
    }
    if versions.is_empty() {
        return Err(at(position, "a block holds at least one version"));
    }
    for (position, key, other) in repeated {
        if other == key || !versions.iter().any(|version| version.key == other) {
            let message = format!("`repeats` {other} names no other version of the task");
            return Err(at(position, message));
        }
    }
    Ok(versions)
}

/// The key the field `name` holds, where it is given, with where it is.
fn optional_key(fields: &mut Fields<'_>, name: &'static str) -> Read<Option<(Position, Key)>> {
    let Some(node) = fields.get(name) else {
        return Ok(None);
    };
    Ok(Some((node.position, super::reader::key(node)?)))
}

fn read_response(kind: Kind, node: &Node) -> Read<Response> {
    let mut fields = Fields::of(node)?;
    let key = ResponseKey::new(fields.key("key")?);
    let act = read_act(&mut fields)?;
    let arrived = read_arrival(&mut fields)?;
    let channel = fields.word("channel", Channel::parse)?;
    let given = if kind == Kind::Question {
        let mut chosen = Vec::new();
        for label in fields.list("chosen")? {
            chosen.push(super::reader::scalar(label)?);
        }
        Given::Answer {
            chosen,
            words: fields.optional_text("words")?,
            notes: fields.optional_text("notes")?,
        }
    } else {
        Given::Outcome {
            verdict: fields.word("verdict", Verdict::parse)?,
            reason: fields.optional_text("reason")?,
            station: fields.optional_id("station", StationId::parse)?,
        }
    };
    fields.finish()?;
    Ok(Response {
        key,
        act,
        channel,
        arrived,
        given,
    })
}
