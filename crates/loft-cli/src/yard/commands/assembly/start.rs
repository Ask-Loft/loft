//! `loft yard assembly start` (the Start an Assembly Feature): opens the branch's Yard Log as an
//! Assembly's, on the line `greenfield`, with one stage for each station, `order` active, and the
//! first cycle at Order, in one journaled save. An Assembly needs a branch of its own: the start
//! refuses a branch that has a Yard Log, a detached HEAD and a base branch that is the branch
//! itself.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::write::Written;
use yardlog::write::start::Start;
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{OnBranch, Writer};
use crate::yard::branch::{Branch, Unapplied, hold_to};
use crate::yard::caller::Caller;
use crate::yard::commands::read::page_line;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-start/1";
const OUTCOME: &str = "started";

#[derive(Args)]
pub struct StartArgs {
    /// The Assembly's name; the branch's where none is given.
    #[arg(long, value_name = "TEXT")]
    pub name: Option<String>,
    /// The branch this one is merged into, recorded in Yard Log's root, whichever branch git says
    /// this one was cut from.
    #[arg(long, value_name = "BRANCH")]
    pub base: Option<String>,
    /// The branch recorded in Yard Log's root without `--base` where git names no local branch
    /// this one was cut from; `develop` where this is not given.
    #[arg(long, value_name = "BRANCH")]
    pub default_base: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: OnBranch,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: StartArgs) -> Finished {
    let as_json = args.output.json();
    let started = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, started, |_, fields| {
        let assembly = &fields["assembly"];
        format!(
            "Started the Assembly \"{}\" ({}) on {}, at Order; {}",
            assembly["name"].as_str().unwrap_or_default(),
            assembly["short"].as_str().unwrap_or_default(),
            fields["branch"].as_str().unwrap_or_default(),
            page_line(&fields["page"])
        )
    })
}

fn attempt(dir: &Path, args: StartArgs) -> Result<Value, Failure> {
    let named = args.writer.tree.clone();
    let caller = Caller::new(&args.writer.into());
    let dir = &target(
        dir,
        named.as_deref(),
        caller.agent.as_ref(),
        Follows::Directory,
    )?;
    let git = YardGit::default();
    let place = Place::locate(&git, dir)?;
    hold_to(&place, args.beyond.branch.as_deref())?;
    if place.branch.is_none() {
        return Err(Failure::one(
            "detached",
            format!(
                "{}: the worktree is on a detached HEAD; an Assembly belongs to a branch",
                place.tree.display()
            ),
        ));
    }
    let branch = Branch::at(git, place, args.beyond)?;
    let name = branch.store.branch().to_owned();
    let held = branch.store.read()?;
    if !matches!(held, Held::Absent) {
        return Err(branch.refused(&held, vec![has_log(&name)]));
    }
    let base = branch.opening_base(dir, args.base.as_deref(), args.default_base.as_deref())?;
    if base == name {
        return Err(branch.refused(&held, vec![own_base(&name)]));
    }
    let at = crate::yard::now()?;
    let agent = caller.agent().clone();
    let opening = Start {
        branch: name.clone(),
        base: base.clone(),
        name: args.name,
        at,
        agent,
        head: branch.git.head(branch.tree())?,
    };
    let applied = branch.update(|current| {
        if current.is_some() {
            return Err(Unapplied::Refused(has_log(&name)));
        }
        let (log, written) = start_log(&opening).map_err(Unapplied::Failed)?;
        let fields = assembly(&log, &written);
        Ok((log, (written.revision, fields)))
    })?;
    let mut fields = branch.answer(applied)?;
    wrote(caller.agent(), branch.tree(), at);
    fields["base"] = json!(base);
    Ok(fields)
}

fn start_log(opening: &Start) -> Result<(YardLog, Written), Failure> {
    yardlog::write::start::start(opening)
        .map_err(|refusal| Failure::one("invalid", refusal.to_string()))
}

/// The Assembly the start opened, and each stage it wrote, with its key.
fn assembly(log: &YardLog, written: &Written) -> Value {
    let key = log.root.key;
    let section = log.assembly().expect("a start opens an Assembly");
    let stages: Vec<Value> = written
        .blocks
        .iter()
        .map(|(id, key)| json!({ "id": id.as_str(), "key": key.to_string() }))
        .collect();
    json!({
        "assembly": {
            "key": key.to_string(),
            "short": key.short(),
            "name": section.name,
            "line": section.line.name,
            "station": section.line.stations[0].id.as_str(),
        },
        "stages": stages,
    })
}

fn has_log(branch: &str) -> Value {
    failure::error(
        "exists",
        &format!(
            "the branch `{branch}` already has a Yard Log; an Assembly opens its branch's Yard \
             Log, so cut a branch for it first"
        ),
    )
}

fn own_base(branch: &str) -> Value {
    failure::error(
        "base",
        &format!(
            "the base branch would be `{branch}`, the branch itself; an Assembly needs a branch \
             of its own, cut from its base branch"
        ),
    )
}
