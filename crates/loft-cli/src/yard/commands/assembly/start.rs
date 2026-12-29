//! `loft yard assembly start` (the Start an Assembly Feature): opens the branch's Yard Log as an
//! Assembly's, on the line `greenfield`, with one stage for each station, `order` active, and the
//! first cycle at Intent, in one journaled save. An Assembly needs a branch of its own: the start
//! refuses a branch that has a Yard Log, a detached HEAD, and a base branch that is the branch
//! itself or names no branch of the repository. With `--parent` it starts a sub-assembly of a
//! main Assembly instead (the Feature "Start a sub-assembly", in [`super::sub_assembly`]).

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::assembly::titles;
use yardlog::record::line::{Line, StationId};
use yardlog::write::start::Start;
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place};

use super::opening::{self, has_log, missing_base, own_base};
use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, MainArg, Writer, main_task};
use crate::yard::branch::Branch;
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
    /// this one was cut from; `develop` where this is not given. A sub-assembly takes its main's.
    #[arg(long, value_name = "BRANCH")]
    pub default_base: Option<String>,
    /// Start a sub-assembly of the main Assembly on a branch, as `<branch>:<task id>`: the main's
    /// open task that names the sub-assembly of its split. Its base branch is the main's, and its
    /// name the split's.
    #[arg(long, value_name = "BRANCH:TASK", value_parser = main_task,
          conflicts_with_all = ["base", "name"])]
    pub parent: Option<MainArg>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: StartArgs) -> Finished {
    let as_json = args.output.json();
    let started = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, started, |_, fields| {
        let assembly = &fields["assembly"];
        format!(
            "Started the Assembly \"{}\" ({}) on {}, at {}; {}",
            assembly["name"].as_str().unwrap_or_default(),
            assembly["short"].as_str().unwrap_or_default(),
            fields["branch"].as_str().unwrap_or_default(),
            station_title(assembly["station"].as_str().unwrap_or_default()),
            page_line(&fields["page"])
        )
    })
}

/// The title the station `id` of the line `greenfield`, which a start opens, is shown by: Intent
/// for a main Assembly, Specify for a sub-assembly; `id` itself where the line has no such station.
fn station_title(id: &str) -> String {
    let line = Line::greenfield();
    let station = StationId::parse(id).ok();
    (station.and_then(|id| {
        line.station(&id)
            .map(|(_, station)| titles::of_station(station).to_owned())
    }))
    .unwrap_or_else(|| id.to_owned())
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
    let at = crate::yard::now()?;
    let agent = caller.agent().clone();
    let commit = branch.git.head(branch.tree())?;
    if let Some(main) = &args.parent {
        return super::sub_assembly::start(&branch, main, (&agent, at), commit);
    }
    let opened = branch.opening_base(dir, args.base.as_deref(), args.default_base.as_deref())?;
    let base = opened.name;
    if base == name {
        return Err(branch.refused(&held, vec![own_base(&name)]));
    }
    if !opened.known {
        return Err(branch.refused(&held, vec![missing_base(&base, args.base.is_some())]));
    }
    let opening = Start {
        branch: name.clone(),
        base: base.clone(),
        name: args.name,
        at,
        agent,
        head: commit,
    };
    let open = || yardlog::write::start::start(&opening).map_err(|why| opening::invalid(&why));
    let (mut fields, _) = opening::first_write(&branch, open)?;
    wrote(caller.agent(), branch.tree(), at);
    fields["base"] = json!(base);
    Ok(fields)
}
