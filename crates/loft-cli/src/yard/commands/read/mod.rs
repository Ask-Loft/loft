//! `loft yard read` (the Read Yard Log Feature): the branch's Yard Log at its current revision,
//! or only what changed since a revision the agent read before. A read writes nothing but the
//! settling of Yard Log a merge left unsettled; with `--mark-read` it also records, in
//! `~/.yard/last-read.json`, the revision the calling agent read. How a read renders Yard Log is
//! one function, [`shown`], which the page server renders every Yard Log it serves with too; a
//! read then gives each `loft` block's report by its size unless `--reports` asks for it, while
//! the page server keeps every report for the page to draw. A read of an Assembly also gives where
//! its branch stands against its base, and the merges of its main's sub-assemblies that moved it
//! ([`following`]), and the commit of its branch that holds each state root it pinned
//! ([`pinned`]); a change measures that move as a read does, for what it holds back
//! ([`base_facts`]).

pub mod base_facts;
pub mod behind;
pub mod following;

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::answered;
use yardlog::record::body::Body;
use yardlog::{Actor, Agent, Format, Key, YardLog, YardLogKey};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::session::SessionFile;
use yardlog_store::{Held, Place};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, ReadArgs, ReadDetails, Runner};
use crate::yard::branch::{Branch, log_of, revision_of};
use crate::yard::caller::{Caller, Continuations, LastRead};
use crate::yard::failure::{self, Failure};
use crate::yard::page::briefing::{Where, briefing};
use crate::yard::page::render_log::{Selection, closed_by, root, stages, submissions};
use crate::yard::page::render_spec_diff;
use crate::yard::session::guard::{pinned, root_at};
use crate::yard::session::{session_files, totals};
use crate::yard::working_tree::{Follows, resolve, target};
use following::Following;

pub const SCHEMA: &str = "loft-yard-read/6";
const OUTCOME: &str = "read";

/// What a read read, as `--mark-read` records it: Yard Log's key and the revision.
type Marked = (YardLogKey, u64);

pub fn run(root: &Path, args: ReadArgs) -> Finished {
    let as_json = args.output.json();
    let read = document(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, read, |_, fields| summary(fields))
}

/// The actor of a settling a read makes: the calling agent, or the person where it names none.
pub fn settler(caller: &Caller, branch: &Branch) -> Result<Actor, Failure> {
    if let Some(agent) = &caller.agent {
        return Ok(Actor::Agent(agent.clone()));
    }
    let (name, email) = branch.person()?;
    Ok(Actor::Person { name, email })
}

/// What a read on a detached HEAD gives: Yard Log belongs to a branch, so there is none, with no
/// stage at revision 0.
fn detached(place: &Place, port: u16) -> Value {
    json!({
        "tree": place.tree.display().to_string(),
        "commonDir": place.common_dir.display().to_string(),
        "detached": true,
        "revision": 0,
        "page": { "available": false, "port": port },
        "ignored": false,
        "stages": [],
        "submissions": [],
    })
}

/// The calling agent's briefing, as `loft yard read --context --mark-read` gives it: the read
/// it shows is recorded as the agent's last, and an unknown level of the guards is named.
pub fn briefing_of(dir: &Path, agent: Runner, port: u16) -> Result<Value, Failure> {
    let args = ReadArgs {
        since: None,
        versions: false,
        details: ReadDetails {
            reports: false,
            submissions: false,
        },
        mark_read: true,
        context: true,
        agent,
        beyond: Beyond { port },
        output: Output {
            format: Some(crate::out::format::Format::Json),
        },
    };
    let mut briefing = document(dir, args)?;
    // Where Yard Log is open, the guards act, and an unknown level of theirs is named.
    let note = (briefing["yardLog"]["closedBy"] == "open")
        .then(|| crate::yard::session::guard::unknown_level(Path::new(briefing["tree"].as_str()?)))
        .flatten();
    if let (Some(note), Some(text)) = (note, briefing["context"]["text"].as_str()) {
        briefing["context"]["text"] = json!(format!("{text}\n{note}"));
    }
    Ok(briefing)
}

/// Whether `agent`, which works in `dir`, read the Yard Log its briefing would tell of, as
/// [`briefing_of`] marks it. False where there is no Yard Log or it cannot be read. It changes nothing.
pub fn has_read(agent: &Agent, dir: &Path) -> bool {
    let read = || {
        let home = Home::from_env()?;
        let dir = resolve(Some(&home), agent, dir).ok()?;
        let (_, root) = root_at(&dir)?;
        let reader = Continuations::read(Some(&home)).ok()?.identity(agent);
        LastRead::new(&home).own(root.key, &reader).ok()?
    };
    read().is_some()
}

pub fn document(dir: &Path, args: ReadArgs) -> Result<Value, Failure> {
    let caller = Caller::new(&args.agent);
    let git = YardGit::default();
    let dir = target(
        dir,
        args.agent.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let place = Place::locate(&git, &dir)?;
    if place.branch.is_none() {
        return detached_document(&git, &place, &args, &caller);
    }
    let branch = Branch::at(git, place, args.beyond)?;
    let home = Home::from_env();
    let at = crate::yard::now()?;
    let held = branch.open(at, || settler(&caller, &branch))?;
    let held = match &caller.agent {
        Some(agent) => crate::yard::session::carry_on::carry_on(&branch, held, agent, at)?,
        None => held,
    };
    let continuations = Continuations::read(home.as_ref())?;
    let selection = Selection {
        since: args.since,
        every_version: args.versions,
        submissions: args.details.submissions,
    };
    let briefed = match (args.context, &held) {
        (false, _) | (_, Held::Absent) => None,
        (true, Held::Log(log)) => Some((**log).clone()),
        (true, Held::Newer(_)) => branch.store.read_partial()?.map(|partial| partial.log),
    };
    let paused = pauses(&held);
    let nodes = nodes(&held, &dir);
    let following = Following::of(&branch, &held, true);
    let base_moved = following.moved().cloned();
    let (mut fields, read) = shown(&branch, held, &selection, &continuations)?;
    complete(&mut fields, &branch, nodes, (args.since, &args.details));
    following.put(&mut fields);
    pinned::put(&branch, &mut fields);
    let mut before = None;
    if let (Some(agent), Some(home), Some((key, revision))) = (&caller.agent, &home, read) {
        let reader = continuations.identity(agent);
        let last_read = LastRead::new(home);
        if args.details.submissions {
            fields["ownLastRead"] = json!(last_read.own(key, &reader)?);
        }
        before = last_read.before(key, &reader)?;
        if let Some(before) = before {
            fields["lastRead"] = json!(before);
        }
        if args.mark_read {
            last_read.record(key, &reader, revision)?;
        }
    }
    if let Some(moved) = moved(&branch, &paused, before)? {
        fields["yardLog"]["assembly"]["moved"] = moved;
    }
    if args.context {
        let at = Where {
            tree: fields["tree"].as_str().unwrap_or_default(),
            branch: fields["branch"].as_str(),
            page: fields["page"]["url"].as_str(),
            ignored: fields["ignored"] == true,
            closed: fields["yardLog"]["closedBy"]
                .as_str()
                .is_some_and(|by| by != closed_by(false, false)),
            since: before.unwrap_or(0),
            base_moved: base_moved.as_ref(),
        };
        fields["context"] = briefing(briefed.as_ref(), caller.agent(), &continuations, &at);
    }
    Ok(fields)
}

/// Adds what the read gives beside the log itself: the model of each total, the spec nodes the
/// Assembly names, and what the read's options leave out or ask for.
fn complete(
    fields: &mut Value,
    branch: &Branch,
    nodes: Option<Value>,
    (since, details): (Option<u64>, &ReadDetails),
) {
    with_models(
        fields,
        &session_files::read(&branch.store, SessionFile::Tokens),
    );
    if let Some(nodes) = nodes {
        fields["yardLog"]["assembly"]["nodes"] = nodes;
    }
    if !details.reports {
        crate::yard::page::render::without_reports(&mut fields["stages"]);
        let took = (fields.get_mut("yardLog"))
            .and_then(|log| log.get_mut("assembly"))
            .and_then(|assembly| assembly.get_mut("took"));
        if let Some(took) = took
            && let Some(report) = took.as_object_mut().and_then(|took| took.remove("report"))
        {
            took["reportBytes"] = json!(report.to_string().len());
        }
    }
    if let Some(since) = since {
        fields["since"] = json!(since);
    }
    if details.submissions {
        fields["ownLastRead"] = Value::Null;
    }
}

/// Each pause of the Assembly Yard Log holds, by the revision it was made at, with the branch's
/// head it recorded; none for a plain Yard Log.
fn pauses(held: &Held) -> Vec<(u64, Option<String>)> {
    let assembly = log_of(held).and_then(YardLog::assembly);
    (assembly.into_iter().flat_map(|assembly| &assembly.pauses))
        .map(|pause| (pause.deed.act.revision, pause.head.clone()))
        .collect()
}

/// The keys of the spec nodes the tasks of the Assembly Yard Log holds serve, its decisions bear
/// on and its spec diff's answer names, and those beyond the intent; none for a plain Yard Log,
/// nor where there is none.
pub fn named_nodes(held: &Held) -> Option<BTreeSet<Key>> {
    let log = log_of(held).filter(|log| log.assembly().is_some())?;
    let keys: BTreeSet<Key> = log
        .blocks()
        .flat_map(|block| match &block.current().body {
            Body::Task(task) => task.serves.clone(),
            Body::Decision(decision) => decision.bears_on.clone(),
            Body::Approval(approval) => answered::named(&approval.answer).collect(),
            _ => Vec::new(),
        })
        .chain(render_spec_diff::beyond_the_intent(log))
        .collect();
    (!keys.is_empty()).then_some(keys)
}

/// The spec nodes the Assembly Yard Log holds names, each with its kind, label and name as the
/// specification under `dir` holds it, or as its spec diff removed it, by its key (the Features
/// "Work through the tasks", "Record who took each decision" and "Specify the intent").
fn nodes(held: &Held, dir: &Path) -> Option<Value> {
    let keys = named_nodes(held)?;
    render_spec_diff::named(log_of(held)?, dir, &keys)
}

/// Whether the branch moved since the latest of `pauses` made after the agent's last read
/// `before` (the Feature "Stop and resume an Assembly"): the head that pause recorded and the head
/// now, where they differ.
fn moved(
    branch: &Branch,
    pauses: &[(u64, Option<String>)],
    before: Option<u64>,
) -> Result<Option<Value>, Failure> {
    let since_read = pauses
        .iter()
        .rev()
        .find(|(revision, _)| *revision > before.unwrap_or(0));
    let Some((_, Some(from))) = since_read else {
        return Ok(None);
    };
    let to = branch.git.head(branch.tree())?;
    Ok(to
        .filter(|to| to != from)
        .map(|to| json!({ "from": from, "to": to })))
}

/// What a read gives on a detached HEAD, with no Yard Log to read.
fn detached_document(
    git: &YardGit,
    place: &Place,
    args: &ReadArgs,
    caller: &Caller,
) -> Result<Value, Failure> {
    let mut fields = detached(place, args.beyond.port);
    if args.details.submissions {
        fields["sent"] = json!([]);
        fields["ownLastRead"] = Value::Null;
    }
    fields["ignored"] = json!(git.ignores_yard(&place.tree)?);
    if args.context {
        let tree = place.tree.display().to_string();
        let at = Where {
            tree: &tree,
            branch: None,
            page: None,
            ignored: fields["ignored"] == true,
            closed: false,
            since: 0,
            base_moved: None,
        };
        let continuations = Continuations::read(None)?;
        fields["context"] = briefing(None, caller.agent(), &continuations, &at);
    }
    Ok(fields)
}

/// The branch's Yard Log as it is held, as a read gives it, with the key and revision of what it
/// read; it records nothing and settles nothing.
pub fn shown(
    branch: &Branch,
    held: Held,
    selection: &Selection,
    continuations: &Continuations,
) -> Result<(Value, Option<Marked>), Failure> {
    let mut fields = branch.fields(revision_of(&held));
    if selection.submissions {
        fields["sent"] = json!([]);
    }
    fields["ignored"] = json!(branch.git.ignores_yard(branch.tree())?);
    let (log, left_out) = match held {
        Held::Log(log) => (*log, None),
        // Yard Log of a newer format is read for what this `loft` can read of it.
        Held::Newer(_) => match branch.store.read_partial()? {
            Some(partial) => (partial.log, Some(partial.left_out)),
            None => return Ok((absent(fields, branch), None)),
        },
        Held::Absent => return Ok((absent(fields, branch), None)),
    };
    if let Some(left_out) = left_out {
        fields["leftOut"] = json!(left_out);
    }
    let closed_by_merge = !log.is_closed() && branch.closed_by_merge(&log)?;
    let marked = read_of(&log);
    let log = if closed_by_merge {
        read_as_shipped(log)
    } else {
        log
    };
    fields["yardLog"] = root(&log, closed_by_merge);
    if let Some(assembly) = fields["yardLog"].get_mut("assembly") {
        // A labels file that does not read gives no label, as before a publish wrote one.
        if let Ok(Some(labels)) = branch.store.labels() {
            assembly["label"] = json!(labels.label.to_string());
            let nodes = labels.nodes.iter().map(|bound| match &bound.label {
                Some(label) => json!({ "node": bound.node.to_string(), "label": label }),
                None => json!({ "node": bound.node.to_string() }),
            });
            assembly["labeledNodes"] = Value::Array(nodes.collect());
        }
    }
    // A main that no worktree holds, or that gives no part yet, leaves a sub-assembly its own.
    if log.is_sub_assembly()
        && let Ok((_, main)) = branch.main_of(&log)
        && let Some(assembly) = fields["yardLog"].get_mut("assembly")
    {
        render_spec_diff::took::put(&log, &main, assembly);
    }
    fields["stages"] = Value::Array(stages(&log, selection));
    fields["submissions"] = Value::Array(submissions(&log, continuations));
    if selection.submissions {
        fields["sent"] = crate::yard::page::render_log::sent(&log);
    }
    Ok((fields, Some(marked)))
}

/// `log`, which the base branch holds, as a read gives it: an Assembly reads as shipped, so each
/// of its stages and tasks still open reads as closed, as the write that ships one closes them,
/// with the Act of its last change; nothing is written.
fn read_as_shipped(mut log: YardLog) -> YardLog {
    if log.assembly().is_some() {
        let last = log.root.acts.last().unwrap_or(&log.root.opened).clone();
        yardlog::write::ship::close_open(&mut log, &last);
    }
    log
}

/// Adds to the Assembly a read gives in `fields`, where it gives one, the models its sessions'
/// token totals, `totals`, name.
pub fn with_models(fields: &mut Value, totals: &[Value]) {
    if let Some(assembly) = fields["yardLog"].get_mut("assembly") {
        assembly["models"] = json!(totals::models(totals));
    }
}

fn read_of(log: &YardLog) -> Marked {
    (log.root.key, log.root.revision)
}

/// What a read gives of a branch that has no Yard Log yet.
fn absent(mut fields: Value, branch: &Branch) -> Value {
    fields["yardLog"] = json!({
        "title": branch.store.branch(),
        "branch": branch.store.branch(),
        "format": Format::CURRENT.to_string(),
        "closedBy": "open",
        "merged": [],
    });
    fields["stages"] = json!([]);
    fields["submissions"] = json!([]);
    fields
}

/// One line for a person at a terminal.
fn summary(fields: &Value) -> String {
    let stages = fields["stages"].as_array().map_or(0, Vec::len);
    let closed = match fields["yardLog"]["closedBy"].as_str() {
        Some(by) if by != closed_by(false, false) => format!(", closed by the {by}"),
        _ => String::new(),
    };
    format!(
        "Yard Log of {} at revision {}: {stages} stages{closed}; {}",
        fields["branch"].as_str().unwrap_or("a detached HEAD"),
        fields["revision"],
        page_line(&fields["page"])
    )
}

/// The page's address for a person, or that it is unavailable.
pub fn page_line(page: &Value) -> String {
    match page["url"].as_str() {
        Some(url) => format!("page {url}"),
        None => format!("page unavailable (port {})", page["port"]),
    }
}
