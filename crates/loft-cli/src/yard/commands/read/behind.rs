//! Where an Assembly's branch stands against its base, as `loft yard read` gives it (the Feature
//! "Follow the base"): the base as git last fetched it, from the remote-tracking branch the local
//! base branch tracks, else the local base branch, with its tip and the branch's merge base with
//! it; the move, the commits from that merge base to the tip; and what the move touches, each file
//! it changes and each spec node it changes, by comparing `spec/` at the merge base and at the
//! tip, each marked where it touches the Assembly. Nothing is fetched, and where git fails or the
//! base shares no history with the branch, the read gives no such position.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::standing::behind::{HeldTo, MovedNode, touches};
use yardlog::{Key, YardLog};
use yardlog_store::base::Behind;

use crate::yard::branch::Branch;
use crate::yard::page::render_spec_diff;
use crate::yard::page::views::{moved, part};

/// Where the branch of the Assembly whose Yard Log is `log` stands against its base, as `branch`'s
/// git last fetched it, with `split`, the Yard Log of its main Assembly or its own where it is a
/// main whose spec diff is approved, and `main`, the main's where it is a sub-assembly.
pub fn behind(
    branch: &Branch,
    log: &YardLog,
    (split, main): (Option<&YardLog>, Option<&YardLog>),
    fork: &Behind,
) -> Value {
    let tip = fork.tip.as_str();
    let mut given = json!({
        "base": fork.base,
        "tip": tip,
        "mergeBase": fork.merge_base,
        "level": fork.commits.is_empty(),
        "commits": fork.commits.iter().map(|commit| json!({
            "hash": commit.hash,
            "subject": commit.subject,
        })).collect::<Vec<_>>(),
    });
    let files: BTreeSet<&str> = (fork.commits.iter())
        .flat_map(|commit| &commit.files)
        .map(|file| file.path.as_str())
        .collect();
    let tree = branch.tree();
    let (nodes, uncompared) = if fork.commits.is_empty() {
        (Vec::new(), None)
    } else {
        match moved::moved(tree, (&fork.merge_base, tip)) {
            Ok(nodes) => (nodes, None),
            Err(why) => (Vec::new(), Some(why)),
        }
    };
    let held = HeldTo {
        files: own_files(branch, &fork.merge_base),
        diff: spec_diff(log),
        named: match main {
            Some(main) => yardlog::assembly::parts::named_for(main, log),
            None => render_spec_diff::answer_names(log),
        },
        as_approved: split.map_or_else(BTreeSet::new, |split| {
            as_approved(branch, split, &nodes, tip)
        }),
    };
    let touched = touches(files.iter().copied(), &nodes, &held);
    given["files"] = (files.iter())
        .map(|path| json!({ "path": path, "touches": touched.files.contains(*path) }))
        .collect();
    given["nodes"] = (nodes.iter())
        .map(|node| {
            json!({
                "key": node.key.to_string(),
                "kind": node.kind,
                "name": node.name,
                "change": node.touch.as_str(),
                "touches": touched.nodes.contains(&node.key),
            })
        })
        .collect();
    if let Some(why) = uncompared {
        given["uncompared"] = json!(why);
    }
    given["touches"] = json!(touched.any());
    given
}

/// The files the branch's own commits since `merge_base` change; none where git cannot say.
fn own_files(branch: &Branch, merge_base: &str) -> BTreeSet<String> {
    let commits = branch.git.commits(branch.tree(), Some(merge_base));
    (commits.ok().flatten().into_iter().flatten())
        .flat_map(|commit| commit.files)
        .map(|file| file.path)
        .collect()
}

/// The nodes the spec diff of `log` adds, changes or removes; none before it has one.
fn spec_diff(log: &YardLog) -> Option<BTreeSet<Key>> {
    let lists = render_spec_diff::nodes(log)?;
    let keys = ["added", "changed", "removed"]
        .into_iter()
        .flat_map(|list| lists[list].as_array().cloned().unwrap_or_default())
        .filter_map(|entry| entry["key"].as_str().and_then(|key| Key::parse(key).ok()));
    Some(keys.collect())
}

/// The nodes of `nodes` that stand at the commit `tip` as the approved spec diff of the main
/// Assembly whose Yard Log is `main` has them: those of that spec diff whose own content is the
/// same at `tip` and at the commit the spec diff was pinned at. None where it was pinned at no
/// commit, or either commit's `spec/` does not read.
fn as_approved(branch: &Branch, main: &YardLog, nodes: &[MovedNode], tip: &str) -> BTreeSet<Key> {
    let pinned = (main.assembly().and_then(|assembly| assembly.pins.last()))
        .and_then(|pin| pin.commit.as_deref());
    let Some(pinned) = pinned else {
        return BTreeSet::new();
    };
    let approved: BTreeSet<String> = render_spec_diff::approved_nodes(main).into_iter().collect();
    let candidates: BTreeSet<Key> = (nodes.iter())
        .map(|node| node.key)
        .filter(|key| approved.contains(&key.to_string()))
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    match part::changed_between(branch.tree(), (pinned, tip), &candidates) {
        Ok(differing) => candidates.difference(&differing).copied().collect(),
        Err(_) => BTreeSet::new(),
    }
}
