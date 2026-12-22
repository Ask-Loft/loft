//! `loft yard assembly pr` (the Features "Ship an Assembly" and "Drop an Assembly"): the agent
//! records the pull request of the Assembly's ship request as it read it from the forge with the
//! forge's own command line: its address, number and state, and the commit pushed. `loft` reaches
//! no forge. Each record is kept, the latest standing for the pull request, and one that leaves
//! out what its state needs is refused. A merged pull request, with its merge commit, records the
//! merge and closes Yard Log as shipped, and Yard Client keeps in its home the record of what the
//! Assembly took (the Feature "Size the work"); a dropped Assembly takes only the closing of its
//! pull request. An Assembly whose base branch holds its Yard Log is shipped, and takes only the
//! record of its merge. A sub-assembly's merge then reaches its main Assembly, and a main's agent
//! records the merge of the sub-assembly its task names with `--task` (the Feature "Ship a split
//! feature"). A pull request is not recorded as open while a move of the base that touches the
//! Assembly waits on the person (the Feature "Follow the base").

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::write::Facts;
use yardlog::write::ship::{Pull, PullState, Unshipped, pull};
use yardlog::{Actor, Time, YardLog};

use super::ship::from_main;
use super::ship::told::{self, MainOf, Record};
use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::read::base_facts::{self, Learn};
use crate::yard::commands::read::page_line;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-pr/1";

#[derive(Args)]
pub struct PrArgs {
    /// The pull request's address, as the forge gives it.
    #[arg(long, value_name = "URL")]
    pub url: String,
    /// The pull request's number, as the forge gives it.
    #[arg(long, value_name = "NUMBER")]
    pub number: u64,
    /// Its state, in any case, as the forge gives it: `closed` is one closed without a merge.
    #[arg(long, value_name = "STATE", ignore_case = true,
          value_parser = ["open", "closed", "merged"])]
    pub state: String,
    /// The commit pushed to it, which an open pull request needs.
    #[arg(long, value_name = "COMMIT")]
    pub commit: Option<String>,
    /// The merge commit, which a merged pull request needs.
    #[arg(long, value_name = "COMMIT")]
    pub merge_commit: Option<String>,
    /// When the forge merged it, in RFC 3339.
    #[arg(long, value_name = "TIME")]
    pub merged_at: Option<Time>,
    /// The task of the main Assembly, by its id or its key, that names the sub-assembly whose
    /// pull request merged: run by the main's agent with `--state merged`, the merge is recorded
    /// in the main and in the sub-assembly's Yard Log, where a worktree on its branch holds it.
    #[arg(long, value_name = "ID")]
    pub task: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: PrArgs) -> Finished {
    let as_json = args.output.json();
    let recorded = attempt(root, args);
    failure::end(SCHEMA, as_json, recorded, |outcome, fields| {
        let page = page_line(&fields["page"]);
        if let Some(task) = fields["task"]["id"].as_str() {
            return format!(
                "{} the merge of the sub-assembly the task `{task}` names; {page}",
                if outcome == "unchanged" {
                    "Held already"
                } else {
                    "Recorded"
                }
            );
        }
        let pull = &fields["pull"];
        format!(
            "{} pull request #{} as {}; {page}",
            if outcome == "shipped" {
                "Shipped the Assembly with its"
            } else {
                "Recorded"
            },
            pull["number"],
            pull["state"].as_str().unwrap_or_default(),
        )
    })
}

fn attempt(dir: &Path, args: PrArgs) -> Result<(&'static str, Value), Failure> {
    let state = PullState::given(&args.state).expect("clap checks it");
    if args.task.is_some() && state != PullState::Merged {
        return Err(Failure::Usage(
            "--task records the merge of a sub-assembly's pull request: give it with `--state \
             merged`"
                .to_owned(),
        ));
    }
    let caller = Caller::new(&args.writer.clone().into());
    let dir = &target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, args.beyond)?;
    let agent = caller.agent().clone();
    let at = crate::yard::now()?;
    let settler = agent.clone();
    let held = branch.open(at, || Ok(Actor::Agent(settler)))?;
    if state != PullState::Merged && branch.merged(&held)? {
        return Err(branch.refused(&held, vec![failure::error("shipped", branch::SHIPPED)]));
    }
    let record = Pull {
        url: args.url,
        number: args.number,
        state,
        commit: args.commit,
        merge: args.merge_commit.map(|commit| (commit, args.merged_at)),
        at,
        agent: agent.clone(),
    };
    if let Some(task) = &args.task {
        let merge = record.checked();
        let merge = merge.map_err(|why| branch.refused(&held, vec![refusal(&why)]))?;
        let (commit, _) = merge.expect("a merged pull request gives its merge");
        return from_main::record(&branch, &held, task, (&record, &commit));
    }
    // A pull request recorded as open waits while a move of the base waits on the person.
    let learn = Learn {
        moving: state == PullState::Open,
        ..Learn::default()
    };
    let base = base_facts::learned(&branch, &held, &learn);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let facts = Facts {
            base: base.clone(),
            ..branch.facts(Some(&log), None).map_err(Unapplied::Failed)?
        };
        let (key, revision) = pull(&mut log, &record, &facts)
            .map_err(|unshipped| Unapplied::Refused(refusal(&unshipped)))?;
        let fields = recorded(&log, key);
        Ok((log, (revision, fields)))
    })?;
    let mut fields = branch.answer(applied)?;
    wrote(&agent, branch.tree(), at);
    if let Some((commit, _)) = record.merge.as_ref().filter(|_| state == PullState::Merged) {
        super::shipped::keep(&branch.store);
        // A sub-assembly's root names its main from its start on, so Yard Log as it was opened
        // names the same main as the record leaves it.
        if let Some(main) = branch::log_of(&held).and_then(MainOf::of) {
            fields["main"] = told::tell(&branch, main, &Record::Merged(commit), (&agent, at));
        }
    }
    let shipped = fields["assembly"]["state"] == "shipped";
    Ok((if shipped { "shipped" } else { "recorded" }, fields))
}

/// The Assembly as the record leaves it, and the record `key`.
fn recorded(log: &YardLog, key: yardlog::record::keys::PullKey) -> Value {
    let assembly = log
        .assembly()
        .expect("only an Assembly records a pull request");
    let pull = (assembly.pulls.iter())
        .find(|pull| pull.key == key)
        .expect("the pull request was recorded");
    let mut given = json!({
        "key": key.to_string(),
        "request": pull.request.to_string(),
        "url": pull.url,
        "number": pull.number,
        "state": pull.state,
    });
    if let Some(commit) = &pull.commit {
        given["commit"] = json!(commit);
    }
    json!({ "assembly": super::ship::left(log), "pull": given })
}

fn refusal(unshipped: &Unshipped) -> Value {
    let kind = match unshipped {
        Unshipped::Plain => "plain",
        Unshipped::Shipped => "shipped",
        Unshipped::Dropped => "dropped",
        Unshipped::Closed => "closed",
        Unshipped::Unapproved => "gate",
        Unshipped::NoMergeCommit => "merge-commit",
        Unshipped::NoCommit => "commit",
        Unshipped::NoAddress => "url",
        Unshipped::NoNumber => "number",
        Unshipped::BaseMoved(_) => "base-moved",
    };
    failure::error(kind, &unshipped.to_string())
}
