//! `loft yard upgrade` (the Upgrade open Yard Logs Feature): every branch's Yard Log under the
//! tree's `.yard/` that is open and in an older format, written in this `loft`'s format, each
//! under its own lock, whole or not at all. Closed Yard Log and Yard Log already in this
//! format are left as they are; one of a newer format, or one that does not read, is left and
//! named, and the command exits 1. Then the machine's Codex events are moved and each open Yard
//! Log's totals files settled, under the page server's lock and unless a page server holds it
//! (`totals`); where that step fails to settle a file, the command still reports each Yard Log's
//! fate, names the file, and exits 1. The person runs it, so it takes no `--session`.

mod events;
mod totals;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use yardlog::{Actor, Format};
use yardlog_store::git::YardGit;
use yardlog_store::session::branches;
use yardlog_store::{Held, Place, YardStoreError};

use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::yard::args::UpgradeArgs;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::failure::Failure;
use totals::Classifying;

const SCHEMA: &str = "loft-yard-upgrade/1";
const OUTCOME: &str = "upgraded";
/// Some Yard Log was left for a newer `loft`, or did not read.
const LEFT: &str = "left some";
/// The totals step failed to settle a file.
const FAILED: &str = "failed";

/// What became of each branch's Yard Log, by its branch, and of the totals files.
type Ran = (Vec<(String, Fate)>, Classifying);

/// What became of one branch's Yard Log.
enum Fate {
    Upgraded {
        key: String,
        from: Format,
    },
    Current {
        key: String,
    },
    Left {
        key: Option<String>,
        reason: String,
        fails: bool,
    },
}

pub fn run(root: &Path, args: &UpgradeArgs) -> Finished {
    let as_json = args.output.json();
    let (fates, classifying) = match attempt(root, args) {
        Ok(done) => done,
        Err(failure) => return failure.finish(SCHEMA, as_json),
    };
    let (mut fields, errors) = result(&fates);
    classifying.add_to(&mut fields);
    let outcome = if classifying.failed() {
        FAILED
    } else if !errors.is_empty() {
        LEFT
    } else {
        OUTCOME
    };
    let code = if outcome == OUTCOME {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    };
    let finished = Finished::with(code, outcome, &errors);
    if as_json {
        json::print(&json::result(SCHEMA, outcome, fields, errors));
    } else {
        outln!(
            "Upgraded {} Yard Logs; {} already current; {} left; classified {} totals files",
            fields["upgraded"].as_array().map_or(0, Vec::len),
            fields["current"].as_array().map_or(0, Vec::len),
            fields["left"].as_array().map_or(0, Vec::len),
            fields["classified"].as_array().map_or(0, Vec::len),
        );
        if let Some(reason) = fields["totalsLeft"]["reason"].as_str() {
            outln!("Totals files left: {reason}");
        }
        let unsettled = &fields["totalsFailed"];
        if let (Some(path), Some(message)) =
            (unsettled["path"].as_str(), unsettled["message"].as_str())
        {
            outln!("Totals not settled: {path}: {message}");
        }
    }
    finished
}

fn attempt(dir: &Path, args: &UpgradeArgs) -> Result<Ran, Failure> {
    let git = YardGit::default();
    let place = Place::locate(&git, dir)?;
    let (mut fates, mut open) = (Vec::new(), Vec::new());
    for name in branches(&place.tree)? {
        let branch = Branch::at(YardGit::default(), place.on(&name), args.beyond.clone())?;
        let fate = fate(&branch)?;
        if matches!(fate, Fate::Upgraded { .. } | Fate::Current { .. }) {
            // Another branch's Yard Log came with a merge or a branch cut from it: its files wait
            // for the history sync, and only the worktree's own branch sends what is rewritten.
            let own = place.branch.as_deref() == Some(name.as_str());
            let store = if own {
                branch.store
            } else {
                branch.store.with_outbox(None)
            };
            open.push((name.clone(), store));
        }
        fates.push((name, fate));
    }
    Ok((fates, totals::classify(&open)))
}

fn fate(branch: &Branch) -> Result<Fate, Failure> {
    let left = |key: Option<String>, reason: String, fails: bool| Fate::Left { key, reason, fails };
    let log = match branch.store.read() {
        Ok(Held::Log(log)) => log,
        Ok(Held::Newer(format)) => {
            let reason = format!("written in {format}, newer than this `loft` writes");
            return Ok(left(None, reason, true));
        }
        Ok(Held::Absent) => return Ok(left(None, "has no root".to_owned(), true)),
        Err(error @ YardStoreError::Unreadable { .. }) => {
            return Ok(left(None, error.to_string(), true));
        }
        Err(error) => return Err(error.into()),
    };
    let key = log.root.key.to_string();
    if log.is_closed() || branch.closed_by_merge(&log)? {
        return Ok(left(Some(key), "closed".to_owned(), false));
    }
    if log.root.format >= Format::CURRENT {
        return Ok(Fate::Current { key });
    }
    let (name, email) = crate::yard::commands::answer::person(branch)?;
    let actor = Actor::Person { name, email };
    let at = crate::yard::now()?;
    let upgraded = branch.update(|current| {
        // Gone since it was read: nothing is written in its place.
        let mut log = current.ok_or(Unapplied::Refused(()))?;
        let from = yardlog::write::upgrade(&mut log, at, actor);
        Ok((log, from))
    })?;
    Ok(match upgraded {
        Ok(Some(from)) => Fate::Upgraded { key, from },
        Ok(None) => Fate::Current { key },
        Err(()) => left(Some(key), "has no root".to_owned(), true),
    })
}

fn result(fates: &[(String, Fate)]) -> (Value, Vec<Value>) {
    let (mut upgraded, mut current, mut left, mut errors) = (vec![], vec![], vec![], vec![]);
    for (branch, fate) in fates {
        match fate {
            Fate::Upgraded { key, from } => {
                upgraded.push(json!({ "branch": branch, "key": key, "from": from.to_string() }));
            }
            Fate::Current { key } => current.push(json!({ "branch": branch, "key": key })),
            Fate::Left { key, reason, fails } => {
                let mut entry = json!({ "branch": branch, "reason": reason });
                if let Some(key) = key {
                    entry["key"] = json!(key);
                }
                left.push(entry);
                if *fails {
                    let message = format!("the Yard Log of `{branch}` is left: {reason}");
                    errors.push(crate::yard::failure::error("left", &message));
                }
            }
        }
    }
    let fields = json!({ "upgraded": upgraded, "current": current, "left": left });
    (fields, errors)
}
