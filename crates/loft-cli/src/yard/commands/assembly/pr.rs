//! `loft yard assembly pr` (the Features "Ship an Assembly" and "Drop an Assembly"): the agent
//! records the pull request of the Assembly's ship request as it read it from the forge with the
//! forge's own command line: its address, number and state, and the commit pushed. `loft` reaches
//! no forge. Each record is kept, the latest standing for the pull request, and one that leaves
//! out what its state needs is refused. A merged pull request, with its merge commit, records the
//! merge and closes Yard Log as shipped; Yard Log its agent closed before the merge takes that
//! record alone, once the person approved the ship request, keeping the agent's close, and a
//! dropped Assembly only the closing of its pull request. An Assembly whose base branch holds its
//! Yard Log is shipped, and takes only the record of its merge, or the closing of its open pull
//! request, as after a merge made by hand, which records the merge the base branch shows with it.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::write::ship::{self, Pull, PullState, Unshipped, pull};
use yardlog::{Actor, Time, YardLog};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied, log_of};
use crate::yard::caller::Caller;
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
        let pull = &fields["pull"];
        format!(
            "{} pull request #{} as {}; {}",
            match outcome {
                "shipped" => "Shipped the Assembly with its",
                _ if fields["assembly"]["state"] == "shipped" => "Recorded the shipped Assembly's",
                _ => "Recorded",
            },
            pull["number"],
            pull["state"].as_str().unwrap_or_default(),
            page_line(&fields["page"])
        )
    })
}

fn attempt(dir: &Path, args: PrArgs) -> Result<(&'static str, Value), Failure> {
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
    let state = PullState::given(&args.state).expect("clap checks it");
    // Merged by hand, with a pull request recorded as open: the forge gives no merge to record.
    let by_hand = state != PullState::Merged && branch.merged(&held)?;
    let closes = state == PullState::Closed
        && log_of(&held).is_some_and(|log| ship::is_open(log, args.number));
    if by_hand && !closes {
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
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let facts = branch.facts(Some(&log), None).map_err(Unapplied::Failed)?;
        let arrival = if by_hand {
            branch.arrival(&log).map_err(Unapplied::Failed)?
        } else {
            None
        };
        // Dated before the pull request is recorded, which is a change to Yard Log of its own.
        let merge = arrival.map(|seen| ship::merge_from_base(&log, seen, facts.head.clone()));
        let (key, _) = pull(&mut log, &record, &facts)
            .map_err(|unshipped| Unapplied::Refused(refusal(&unshipped)))?;
        if let Some(merge) = merge {
            let recorder = Actor::Agent(agent.clone());
            ship::seen(&mut log, merge, (recorder, at), &facts);
        }
        let given = (log.root.revision, recorded(&log, key));
        Ok((log, given))
    })?;
    let fields = branch.answer(applied)?;
    wrote(&agent, branch.tree(), at);
    let shipped = state == PullState::Merged;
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
    let state = yardlog::assembly::standing::standing(log, false)
        .map_or("at work", |standing| standing.state.as_str());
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
    json!({
        "assembly": {
            "key": log.root.key.to_string(),
            "short": log.root.key.short(),
            "state": state,
        },
        "pull": given,
    })
}

fn refusal(unshipped: &Unshipped) -> Value {
    let kind = match unshipped {
        Unshipped::Plain => "plain",
        Unshipped::Shipped => "shipped",
        Unshipped::Dropped => "dropped",
        Unshipped::Closed | Unshipped::ClosedUnapproved => "closed",
        Unshipped::Unapproved => "gate",
        Unshipped::NoMergeCommit => "merge-commit",
        Unshipped::NoCommit => "commit",
        Unshipped::NoAddress => "url",
        Unshipped::NoNumber => "number",
    };
    failure::error(kind, &unshipped.to_string())
}
