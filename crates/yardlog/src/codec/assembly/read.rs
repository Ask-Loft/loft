//! Reading the root's `assembly` section back, refusing a line Yard Client does not run.

use loft_common::yaml::Node;

use crate::actor::act::{Actor, Channel};
use crate::codec::acts::{read_act, read_actor};
use crate::codec::reader::{Fields, Read, at, each, id, key, scalar, time};
use crate::record::assembly::{
    Accepted, Assembly, Cause, Commit, Cycle, CycleEnd, Deed, Dropped, Ending, FileChange,
    MainReturn, MergeBase, Merged, Move, NamedSub, Pause, PausedBy, Pin, PullRequest, Resume,
    Return, SplitShipped, SubEnded, SubEnding,
};
use crate::record::format::Format;
use crate::record::keys::{
    BlockKey, CycleKey, PauseKey, PullKey, ResponseKey, ReturnKey, StageKey, YardLogKey,
};
use crate::record::line::{GREENFIELD, GateId, Line, Station, StationGate, StationId};

pub(in crate::codec) fn read(node: &Node, format: Format) -> Read<Assembly> {
    let mut fields = Fields::of(node)?;
    let name = fields.text("name")?;
    let line = read_line(fields.required("line")?)?;
    let cycles = each(fields.list("cycles")?, read_cycle)?;
    let pauses = each(fields.list("pauses")?, read_pause)?;
    let returns = each(fields.list("returns")?, read_return)?;
    let pins = each(fields.list("pins")?, read_pin)?;
    let pulls = each(fields.list("pulls")?, read_pull)?;
    let moves = each(fields.list("moves")?, read_move)?;
    let merge_bases = each(fields.list("mergeBases")?, read_merge_base)?;
    let dropped = fields.get("dropped").map(read_dropped).transpose()?;
    let merged = (fields.get("merged"))
        .map(|node| read_merged(node, format))
        .transpose()?;
    let shipped = fields.get("shipped").map(read_shipped).transpose()?;
    fields.finish()?;
    Ok(Assembly {
        name,
        line,
        cycles,
        pauses,
        returns,
        pins,
        pulls,
        moves,
        merge_bases,
        dropped,
        merged,
        shipped,
    })
}

/// A sub-assembly by its number, its name and, once it has started, its Yard Log.
fn read_named_sub(fields: &mut Fields<'_>) -> Read<NamedSub> {
    let found = fields.required("number")?;
    let number = u32::try_from(fields.integer("number")?)
        .map_err(|_| at(found.position, "a sub-assembly's number is too large"))?;
    Ok(NamedSub {
        number,
        name: fields.text("name")?,
        key: (fields.get("key").map(key).transpose()?).map(YardLogKey::new),
    })
}

fn read_move(node: &Node) -> Read<Move> {
    let mut fields = Fields::of(node)?;
    let found = fields.required("kind")?;
    let kind = scalar(found)?;
    let act = read_act(&mut fields)?;
    // A sub-assembly's merge is the only way a base moves that Yard Log records.
    if kind != "merged" {
        return Err(at(
            found.position,
            format!("`{kind}` is not how a base moves"),
        ));
    }
    let mut sub = Fields::of(fields.required("subAssembly")?)?;
    let named = read_named_sub(&mut sub)?;
    sub.finish()?;
    let commit = fields.text("commit")?;
    fields.finish()?;
    Ok(Move {
        act,
        sub: named,
        commit,
    })
}

fn read_shipped(node: &Node) -> Read<SplitShipped> {
    let mut fields = Fields::of(node)?;
    let act = read_act(&mut fields)?;
    let subs = each(fields.list("subAssemblies")?, read_sub_ended)?;
    fields.finish()?;
    Ok(SplitShipped { act, subs })
}

fn read_sub_ended(node: &Node) -> Read<SubEnded> {
    let mut fields = Fields::of(node)?;
    let sub = read_named_sub(&mut fields)?;
    let found = fields.required("ended")?;
    let how = match scalar(found)?.as_str() {
        "merged" => SubEnding::Merged {
            commit: fields.text("commit")?,
        },
        "dropped" => SubEnding::Dropped {
            reason: fields.optional_text("reason")?,
        },
        other => {
            return Err(at(
                found.position,
                format!("`{other}` is not how a sub-assembly ends"),
            ));
        }
    };
    fields.finish()?;
    Ok(SubEnded { sub, how })
}

fn read_dropped(node: &Node) -> Read<Dropped> {
    let mut fields = Fields::of(node)?;
    let dropped = Dropped {
        act: read_act(&mut fields)?,
        reason: fields.text("reason")?,
        head: fields.optional_text("head")?,
    };
    fields.finish()?;
    Ok(dropped)
}

/// The merge, whose `station` only a root of [`Format::MERGE_STATION`] or later holds.
fn read_merged(node: &Node, format: Format) -> Read<Merged> {
    let mut fields = Fields::of(node)?;
    let act = read_act(&mut fields)?;
    let commit = fields.text("commit")?;
    let at_time = fields.get("mergedAt").map(time).transpose()?;
    if let Some(found) = fields.get("station")
        && format < Format::MERGE_STATION
    {
        return Err(at(
            found.position,
            format!("`station` is not a field of a merge in {format}"),
        ));
    }
    let merged = Merged {
        act,
        commit,
        at: at_time,
        station: fields.optional_id("station", StationId::parse)?,
    };
    fields.finish()?;
    Ok(merged)
}

fn station_id(fields: &mut Fields<'_>, name: &'static str) -> Read<StationId> {
    id(fields.required(name)?, StationId::parse)
}

fn gate_id(node: &Node) -> Read<GateId> {
    id(node, GateId::parse)
}

fn read_line(node: &Node) -> Read<Line> {
    let mut fields = Fields::of(node)?;
    let found = fields.required("name")?;
    let name = scalar(found)?;
    if name != GREENFIELD {
        return Err(at(
            found.position,
            format!("the line `{name}` is not one Yard Client runs; it runs `{GREENFIELD}`"),
        ));
    }
    let stations = each(fields.list("stations")?, read_station)?;
    if stations.is_empty() {
        return Err(at(node.position, "a line holds its stations"));
    }
    fields.finish()?;
    Ok(Line { name, stations })
}

fn read_station(node: &Node) -> Read<Station> {
    let mut fields = Fields::of(node)?;
    let id = station_id(&mut fields, "id")?;
    let title = fields.text("title")?;
    let gate = match (fields.get("ends"), fields.get("opens")) {
        (Some(_), Some(found)) => {
            return Err(at(
                found.position,
                "a station's gate ends or opens it, not both",
            ));
        }
        (Some(found), None) => Some(StationGate::Ends(gate_id(found)?)),
        (None, Some(found)) => Some(StationGate::Opens(gate_id(found)?)),
        (None, None) => None,
    };
    let roles = each(fields.list("roles")?, scalar)?;
    fields.finish()?;
    Ok(Station {
        id,
        title,
        gate,
        roles,
    })
}

fn read_deed(fields: &mut Fields<'_>) -> Read<Deed> {
    let act = read_act(fields)?;
    let channel = fields.optional_word("channel", Channel::parse)?;
    let recorder = match fields.get("recordedBy") {
        Some(node) => match read_actor(node)? {
            Actor::Agent(agent) => Some(agent),
            Actor::Person { .. } => {
                return Err(at(node.position, "`recordedBy` names an agent"));
            }
        },
        None => None,
    };
    Ok(Deed {
        act,
        channel,
        recorder,
    })
}

fn read_cycle(node: &Node) -> Read<Cycle> {
    let mut fields = Fields::of(node)?;
    let cycle = Cycle {
        key: CycleKey::new(fields.key("key")?),
        station: station_id(&mut fields, "station")?,
        act: read_act(&mut fields)?,
        head: fields.optional_text("head")?,
        end: fields.get("end").map(read_cycle_end).transpose()?,
    };
    fields.finish()?;
    Ok(cycle)
}

fn read_cycle_end(node: &Node) -> Read<CycleEnd> {
    let mut fields = Fields::of(node)?;
    let found = fields.required("how")?;
    let how = match scalar(found)?.as_str() {
        "gate" => Ending::Gate {
            gate: gate_id(fields.required("gate")?)?,
            approval: ResponseKey::new(fields.key("approval")?),
        },
        "stage" => Ending::Stage(StageKey::new(fields.key("stage")?)),
        "returned" => Ending::Returned(ReturnKey::new(fields.key("return")?)),
        "accepted" => Ending::Accepted(Box::new(read_accepted(&mut fields)?)),
        "dropped" => Ending::Dropped,
        "merged" => Ending::Merged,
        other => {
            return Err(at(
                found.position,
                format!("`{other}` is not how a cycle ends"),
            ));
        }
    };
    let act = read_act(&mut fields)?;
    let head = fields.optional_text("head")?;
    let commits = each(fields.list("commits")?, read_commit)?;
    fields.finish()?;
    Ok(CycleEnd {
        act,
        how,
        head,
        commits,
    })
}

/// A sub-assembly's cycle at Order, ended as accepted in its main: the main's Yard Log, its block
/// that serves intent agreed, the person's approval of it, and that approval's Act and channel.
fn read_accepted(fields: &mut Fields<'_>) -> Read<Accepted> {
    let main = YardLogKey::new(fields.key("main")?);
    let block = BlockKey::new(fields.key("block")?);
    let approval = ResponseKey::new(fields.key("approval")?);
    let mut approved = Fields::of(fields.required("approved")?)?;
    let act = read_act(&mut approved)?;
    let channel = approved.word("channel", Channel::parse)?;
    approved.finish()?;
    Ok(Accepted {
        main,
        block,
        approval,
        act,
        channel,
    })
}

fn read_commit(node: &Node) -> Read<Commit> {
    let mut fields = Fields::of(node)?;
    let hash = fields.text("hash")?;
    let subject = fields.text("subject")?;
    let author = fields.text("author")?;
    let when = fields.time("at")?;
    let files = each(fields.list("files")?, read_file)?;
    fields.finish()?;
    Ok(Commit {
        hash,
        subject,
        author,
        at: when,
        files,
    })
}

fn read_file(node: &Node) -> Read<FileChange> {
    let mut fields = Fields::of(node)?;
    let file = FileChange {
        path: fields.text("path")?,
        added: fields.integer("added")?,
        removed: fields.integer("removed")?,
    };
    fields.finish()?;
    Ok(file)
}

fn read_pause(node: &Node) -> Read<Pause> {
    let mut fields = Fields::of(node)?;
    let key = PauseKey::new(fields.key("key")?);
    let cause = fields.word("cause", Cause::parse)?;
    let deed = read_deed(&mut fields)?;
    let since = fields.get("since").map(time).transpose()?;
    let reason = fields.optional_text("reason")?;
    let head = fields.optional_text("head")?;
    let by = read_paused_by(&mut fields, cause)?;
    let resumed = fields.get("resumed").map(read_resume).transpose()?;
    fields.finish()?;
    Ok(Pause {
        key,
        by,
        deed,
        since,
        reason,
        head,
        resumed,
    })
}

/// What paused an Assembly, by its `cause`: for a sub-assembly paused by its main Assembly's
/// return, the main's Yard Log, `main`, and the return, `return`, which no other pause names.
fn read_paused_by(fields: &mut Fields<'_>, cause: Cause) -> Read<PausedBy> {
    let position = fields.position;
    let named = match (fields.get("main"), fields.get("return")) {
        (Some(main), Some(back)) => Some(MainReturn {
            main: YardLogKey::new(key(main)?),
            back: ReturnKey::new(key(back)?),
        }),
        (None, None) => None,
        (Some(found), None) | (None, Some(found)) => {
            return Err(at(
                found.position,
                "a pause by a main Assembly's return names the main's Yard Log and the return",
            ));
        }
    };
    match (cause, named) {
        (Cause::Person, None) => Ok(PausedBy::Person),
        (Cause::Interruption, None) => Ok(PausedBy::Interruption),
        (Cause::Main, Some(by)) => Ok(PausedBy::Main(by)),
        (Cause::Main, None) => Err(at(
            position,
            "a pause by a main Assembly's return names the main's Yard Log and the return",
        )),
        (Cause::Person | Cause::Interruption, Some(_)) => Err(at(
            position,
            "only a pause by a main Assembly's return names the main's Yard Log and a return",
        )),
    }
}

fn read_resume(node: &Node) -> Read<Resume> {
    let mut fields = Fields::of(node)?;
    let resume = Resume {
        deed: read_deed(&mut fields)?,
        model: fields.optional_text("model")?,
    };
    fields.finish()?;
    Ok(resume)
}

fn read_return(node: &Node) -> Read<Return> {
    let mut fields = Fields::of(node)?;
    let ret = Return {
        key: ReturnKey::new(fields.key("key")?),
        deed: read_deed(&mut fields)?,
        from: station_id(&mut fields, "from")?,
        to: station_id(&mut fields, "to")?,
        reason: fields.text("reason")?,
        rejections: read_rejections(&mut fields)?,
        issues: read_issues(&mut fields)?,
        gaps: (fields.keys("gaps")?.into_iter())
            .map(BlockKey::new)
            .collect(),
    };
    fields.finish()?;
    Ok(ret)
}

/// The rejections a return records. A return that a `loft` wrote before a return could record
/// several records its one rejection as `rejection`.
fn read_rejections(fields: &mut Fields) -> Read<Vec<ResponseKey>> {
    let mut rejections: Vec<ResponseKey> = fields
        .keys("rejections")?
        .into_iter()
        .map(ResponseKey::new)
        .collect();
    if let Some(node) = fields.get("rejection") {
        rejections.push(ResponseKey::new(key(node)?));
    }
    Ok(rejections)
}

/// The issues a return names. A return that a `loft` wrote before a return could name several
/// names its one issue as `issue`.
fn read_issues(fields: &mut Fields) -> Read<Vec<BlockKey>> {
    let mut issues: Vec<BlockKey> = fields
        .keys("issues")?
        .into_iter()
        .map(BlockKey::new)
        .collect();
    if let Some(node) = fields.get("issue") {
        issues.push(BlockKey::new(key(node)?));
    }
    Ok(issues)
}

fn read_pin(node: &Node) -> Read<Pin> {
    let mut fields = Fields::of(node)?;
    let pin = Pin {
        act: read_act(&mut fields)?,
        view: BlockKey::new(fields.key("view")?),
        state_root: fields.text("stateRoot")?,
    };
    // A pin an earlier `loft` wrote names the commit checked out when its view was recorded, which
    // need not hold the approved state: it is read and dropped, and the state root finds the commit.
    fields.optional_text("commit")?;
    fields.finish()?;
    Ok(pin)
}

fn read_merge_base(node: &Node) -> Read<MergeBase> {
    let mut fields = Fields::of(node)?;
    let kept = MergeBase {
        act: read_act(&mut fields)?,
        commit: fields.text("commit")?,
    };
    fields.finish()?;
    Ok(kept)
}

fn read_pull(node: &Node) -> Read<PullRequest> {
    let mut fields = Fields::of(node)?;
    let pull = PullRequest {
        key: PullKey::new(fields.key("key")?),
        act: read_act(&mut fields)?,
        request: BlockKey::new(fields.key("request")?),
        url: fields.text("url")?,
        number: fields.integer("number")?,
        state: fields.text("state")?,
        commit: fields.optional_text("commit")?,
    };
    fields.finish()?;
    Ok(pull)
}
