//! A main Assembly's sub-assemblies as the page lists them in the main's view (the Feature "See a
//! split feature"): each sub-assembly of the split its agreed intent holds, in order, by its
//! number and the name the split gives it. Once started, it gives its key and its branch, and,
//! read from its Yard Log and git in the worktree on its branch, where it stands as the list of
//! Yard Logs reads an Assembly, its last pull request and, while it is at work, the number of
//! commits its branch is behind its base as git last fetched it; or why no worktree gave them.
//! The main's own records give its merge commit once its merge is recorded, and the reason the
//! main dropped its task. Nothing is fetched.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::answered;
use yardlog::record::assembly::Moved;
use yardlog::record::body::{Body, SubAssemblyLog, Task, TaskState};
use yardlog_store::Held;

use crate::yard::branch::{Branch, log_of};
use crate::yard::serve::trees::assembly_entry;

/// The facts of a started sub-assembly that its entry gives as the list gives them.
const STANDING: [&str; 4] = ["state", "station", "stationTitle", "pausedBy"];

/// Each sub-assembly of the split of the main Assembly whose Yard Log `branch` holds as `held`;
/// none for a plain Yard Log, or an Assembly whose agreed intent holds no split.
pub fn of(branch: &Branch, held: &Held) -> Option<Value> {
    let main = log_of(held)?;
    let split = &answered::asked(main)?.split;
    let subs = (1..).zip(split).map(|(number, planned): (u32, _)| {
        let task = task_for(main, number);
        let started = task.and_then(|task| task.sub_assembly.as_ref()?.started.as_ref());
        let name = (planned.name.clone())
            .or_else(|| started.map(|started| started.branch.clone()))
            .unwrap_or_else(|| format!("sub-assembly {number}"));
        let mut entry = json!({ "number": number, "name": name });
        if let Some(task) = task.filter(|task| task.state == TaskState::Dropped) {
            entry["dropped"] = task
                .reason
                .as_ref()
                .map_or_else(|| json!({}), |reason| json!({ "reason": reason }));
        }
        if let Some(commit) = merge_commit(main, number) {
            entry["merged"] = json!({ "commit": commit });
        }
        if let Some(started) = started {
            on_its_branch(branch, started, &mut entry);
        }
        entry
    });
    let subs: Vec<Value> = subs.collect();
    (!subs.is_empty()).then_some(Value::Array(subs))
}

/// The task of the main whose Yard Log is `main` that the sub-assembly `number` works.
fn task_for(main: &YardLog, number: u32) -> Option<&Task> {
    main.blocks().find_map(|block| match &block.current().body {
        Body::Task(task) => (task.sub_assembly.as_ref())
            .is_some_and(|sub| sub.number == number)
            .then_some(task),
        _ => None,
    })
}

/// The commit of the last merge of the sub-assembly `number` that the main whose Yard Log is
/// `main` records as a move of its base.
fn merge_commit(main: &YardLog, number: u32) -> Option<&str> {
    let mut moves = main.assembly().into_iter().flat_map(|a| &a.moves).rev();
    moves.find_map(|moved| match &moved.how {
        Moved::Merged { sub, commit } => (sub.number == number).then_some(commit.as_str()),
    })
}

/// Adds to `entry` what the sub-assembly that runs at `started` gives beside the main's branch
/// `branch`: its key and branch, and whether the worktree on its branch holds its Yard Log, with
/// what that gives, or why not.
fn on_its_branch(branch: &Branch, started: &SubAssemblyLog, entry: &mut Value) {
    entry["key"] = json!(started.key.to_string());
    entry["short"] = json!(started.key.short());
    entry["branch"] = json!(started.branch);
    match branch.sub_assembly(started) {
        Ok((sub, log)) => {
            entry["found"] = json!(true);
            standing(&sub, &log, entry);
        }
        Err(why) => {
            entry["found"] = json!(false);
            entry["why"] = json!(why);
        }
    }
}

/// Adds to `entry` what the sub-assembly whose Yard Log `sub` holds as `log` gives: where it
/// stands, its last pull request, its merge commit where the main recorded none, and while it is
/// at work, how many commits its branch is behind its base.
fn standing(sub: &Branch, log: &YardLog, entry: &mut Value) {
    let on_base = sub.closed_by_merge(log).unwrap_or(false);
    if let Some(listed) = assembly_entry(log, on_base) {
        for field in STANDING {
            if let Some(value) = listed.get(field) {
                entry[field] = value.clone();
            }
        }
    }
    let Some(assembly) = log.assembly() else {
        return;
    };
    if let Some(pull) = assembly.pulls.last() {
        entry["pull"] = json!({ "number": pull.number, "state": pull.state, "url": pull.url });
    }
    if let (None, Some(merged)) = (entry.get("merged"), &assembly.merged) {
        entry["merged"] = json!({ "commit": merged.commit });
    }
    let at_work = assembly.dropped.is_none() && !assembly.merge_recorded() && !on_base;
    let behind = (at_work.then(|| sub.git.behind(sub.tree(), &log.root.base)))
        .and_then(|fork| fork.ok().flatten());
    if let Some(fork) = behind {
        entry["behind"] = json!(fork.commits.len());
    }
}
