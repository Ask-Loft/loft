//! A main Assembly's sub-assemblies as the page lists them in the main's view (the Feature "See a
//! split feature"): each sub-assembly of the split its agreed intent holds, in order, by its
//! number and the name the split gives it. Before it starts, once the person approved the main's
//! plan, it gives whether it is ready to start, waiting or blocked by what it waits on. Once
//! started, it gives its key and its branch, and,
//! read from its Yard Log and git in the worktree on its branch, where it stands as the list of
//! Yard Logs reads an Assembly, its last pull request and, while it is at work, the number of
//! commits its branch is behind its base as git last fetched it; or why no worktree gave them.
//! The main's own records give its merge commit once its merge is recorded, and the reason the
//! main dropped its task. Nothing is fetched. Beside them, each started one gives what its tokens
//! are read from, for the main's whole intent: its own Yard Log where a worktree holds it, else
//! the record of a shipped one that the Yard home keeps.

use std::cell::OnceCell;

use serde_json::{Value, json};
use yardlog::assembly::sizing::shipped::Shipped;
use yardlog::assembly::{answered, ended};
use yardlog::record::body::{SubAssemblyLog, TaskState};
use yardlog::write::split;
use yardlog::{YardLog, query};
use yardlog_store::Held;
use yardlog_store::git::Worktree;
use yardlog_store::home::Home;
use yardlog_store::session::SessionFile;

use super::intent::{Counted, Split};
use super::token_sums;
use crate::yard::branch::{Branch, log_of};
use crate::yard::page::render_assembly;
use crate::yard::serve::trees::assembly_entry;
use crate::yard::session::session_files;

/// The facts of a started sub-assembly that its entry gives as the list gives them.
const STANDING: [&str; 4] = ["state", "station", "stationTitle", "pausedBy"];

/// Each sub-assembly of the split of the main Assembly whose Yard Log `branch` holds as `held`,
/// with what the tokens of each started one are read from; none for a plain Yard Log, or an
/// Assembly whose agreed intent holds no split.
pub fn of(branch: &Branch, held: &Held) -> Option<(Value, Split)> {
    let main = log_of(held)?;
    // The repository's worktrees are listed once, for every sub-assembly started; where git
    // cannot list them, each lookup lists them again and says why.
    let listed = OnceCell::new();
    let worktrees = || {
        let list = || branch.git.worktrees(branch.tree()).ok();
        listed.get_or_init(list).as_deref()
    };
    // The home's records of shipped Assemblies are read once, where a sub-assembly needs them.
    let kept = OnceCell::new();
    let shipped = || kept.get_or_init(|| shipped_records(branch));
    let mut split = Split::of(main);
    let subs = answered::subs(answered::asked(main)?).map(|(number, _)| {
        let task = query::task_for(main, number);
        let started = task.and_then(|task| task.sub_assembly.as_ref()?.started.as_ref());
        let name = split::named_sub(main, number, started).name;
        let mut entry = json!({ "number": number, "name": name });
        if let Some(task) = task.filter(|task| task.state == TaskState::Dropped) {
            entry["dropped"] = task
                .reason
                .as_ref()
                .map_or_else(|| json!({}), |reason| json!({ "reason": reason }));
        }
        if let Some(commit) = split::merge_commit(main, number) {
            entry["merged"] = json!({ "commit": commit });
        }
        if let Some(start) = render_assembly::start(main, number) {
            entry["start"] = start;
        }
        if let Some(started) = started {
            let tokens = on_its_branch((branch, worktrees()), started, &mut entry)
                .unwrap_or_else(|| from_record(shipped(), started));
            split.count(number, &name, tokens);
        }
        entry
    });
    let subs: Vec<Value> = subs.collect();
    (!subs.is_empty()).then_some((Value::Array(subs), split))
}

/// Adds to `entry` what the sub-assembly that runs at `started` gives beside the main's branch
/// `branch`, looked for among `worktrees` where they were listed: its key and branch, and whether
/// the worktree on its branch holds its Yard Log, with what that gives, or why not. Gives the
/// token sums of its Yard Log where a worktree holds it.
fn on_its_branch(
    (branch, worktrees): (&Branch, Option<&[Worktree]>),
    started: &SubAssemblyLog,
    entry: &mut Value,
) -> Option<Counted> {
    entry["key"] = json!(started.key.to_string());
    entry["short"] = json!(started.key.short());
    entry["branch"] = json!(started.branch);
    match branch.sub_assembly(started, worktrees) {
        Ok((sub, log)) => {
            entry["found"] = json!(true);
            standing(&sub, &log, entry);
            let totals = session_files::read(&sub.store, SessionFile::Tokens);
            let activity = session_files::read(&sub.store, SessionFile::Activity);
            Some(Counted::Tree(token_sums::sums(&totals, &activity)))
        }
        Err(why) => {
            entry["found"] = json!(false);
            entry["why"] = json!(why);
            None
        }
    }
}

/// The records the Yard home keeps of the Assemblies that shipped in the repository of `branch`:
/// none where the home cannot be reached or read.
fn shipped_records(branch: &Branch) -> Vec<Shipped> {
    let home = Home::from_env();
    (home.and_then(|home| home.shipped(branch.store.common_dir()).ok())).unwrap_or_default()
}

/// The tokens of the sub-assembly that runs at `started`, as the record among `shipped` of what
/// it took gives their four counts, where there is one that gives them.
fn from_record(shipped: &[Shipped], started: &SubAssemblyLog) -> Counted {
    let record = shipped.iter().find(|record| record.key == started.key);
    record
        .and_then(|record| record.counts)
        .map_or(Counted::Unread, Counted::Shipped)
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
    // Only the count is given, so git counts the commits and reads none of their files.
    let at_work = !ended(assembly, on_base);
    let behind = (at_work.then(|| sub.git.behind_by(sub.tree(), &log.root.base)))
        .and_then(|count| count.ok().flatten());
    if let Some(count) = behind {
        entry["behind"] = json!(count);
    }
}
