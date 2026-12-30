//! A split feature as the page server gives it to the page: the list marks each sub-assembly with
//! its main, named as the list names it, or by the short form of its key where the list holds no
//! main; a main's Yard Log gives each sub-assembly of its split, where it stands, its pull request,
//! its merge commit and how far its branch is behind its base, read in the worktree on its branch;
//! and the page reads where the tree's own Assembly stands against its base as the agent's read
//! does. A main's tokens are in [`tokens`], and what a sub-assembly took from its main in
//! [`took`].

mod tokens;
mod took;

use serde_json::{Value, json};

use super::following::{MOVED, TIP, behind_in, made, main_reading, moved_base};
use super::shipping::{AGENT, MERGE, URL, main_git, merged_in, sub_at_ship};
use super::{MAIN, SUB, main_planned, path, read, sub_started};
use crate::common::Scratch;
use crate::common::served::{Served, log_of};
use crate::common::yard::{HEAD, Yard};

/// The main of the Assembly on `branch` as `listing` marks it.
fn listed_main(listing: &Value, branch: &str) -> Value {
    let trees = (listing["repositories"].as_array().into_iter().flatten())
        .flat_map(|repository| repository["trees"].as_array().into_iter().flatten());
    let entry = (trees.flat_map(|tree| tree["assemblies"].as_array().into_iter().flatten()))
        .find(|entry| entry["branch"] == branch)
        .unwrap_or_else(|| panic!("no Assembly on {branch} is listed: {listing}"));
    entry["assembly"]
        .get("main")
        .cloned()
        .unwrap_or(Value::Null)
}

/// The sub-assemblies of the main Assembly of `yard`, as the page reads them from `served`.
fn subs_of(yard: &Yard, served: &Served) -> Value {
    log_of(yard, served, MAIN)["yardLog"]["assembly"]["subAssemblies"].clone()
}

/// The page server, serving `yard`'s tree, the main's.
fn serving(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

#[test]
fn the_list_marks_a_sub_assembly_with_its_main_by_the_main_s_name_where_it_lists_the_main_and_else_by_its_short_key()
 {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    let main = yard.read("s1", &[])["yardLog"].clone();
    let short = main["assembly"]["short"].clone();
    yard.git = main_git(&yard, &[(&sub, SUB)]);
    let served = Served::start(&yard, &["--tree", &path(&sub)]);
    let alone = served.get("/api/trees").json();
    assert_eq!(
        listed_main(&alone, SUB),
        json!({"key": main["key"], "short": short, "name": short}),
        "{alone}"
    );
    served.post_as_mod("/api/register", &json!({ "tree": path(&yard.scratch) }));
    let listing = served.get("/api/trees").json();
    assert_eq!(
        listed_main(&listing, SUB),
        json!({"key": main["key"], "short": short, "name": main["assembly"]["name"]}),
        "{listing}"
    );
    assert_eq!(
        listed_main(&listing, MAIN),
        Value::Null,
        "a main has no main"
    );
}

#[test]
fn the_page_reads_in_a_main_each_sub_assembly_of_its_split_by_its_name_where_it_stands_and_how_far_it_is_behind_its_base()
 {
    let mut yard = main_planned();
    let (sub, sub_git) = sub_started(&yard, |_| {});
    let started = read(&yard, &sub_git, &sub)["yardLog"].clone();
    let moved = [
        made(MOVED, "Lend books", &["src/lend.rs"]),
        made(TIP, "Give books", &["src/give.rs"]),
    ];
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let beside = main_reading(&yard).with_worktree(&path(&sub), HEAD, Some(SUB));
    yard.git = moved_base(beside, &moved, (&based, &tipped));
    let served = serving(&yard);
    let subs = subs_of(&yard, &served);
    assert_eq!(
        subs,
        json!([
            {"number": 1, "name": "Keep a shelf", "key": started["key"],
             "short": started["assembly"]["short"], "branch": SUB, "found": true,
             "state": "at work", "station": "specify", "stationTitle": "Specify", "behind": 2},
            {"number": 2, "name": "Share it", "start": {"state": "ready"}}
        ])
    );
}

#[test]
fn the_page_reads_where_the_tree_s_own_assembly_stands_against_its_base_as_the_agent_s_read_does() {
    let mut yard = main_planned();
    let moved = [made(MOVED, "Lend books", &["src/lend.rs"])];
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    yard.git = moved_base(main_reading(&yard), &moved, (&based, &tipped));
    let agent = read(&yard, &yard.git, &yard.scratch);
    let served = serving(&yard);
    let page = log_of(&yard, &served, MAIN);
    assert_eq!(
        behind_in(&page)["commits"].as_array().map(Vec::len),
        Some(1),
        "{page}"
    );
    assert_eq!(behind_in(&page), behind_in(&agent));
}

#[test]
fn a_started_sub_assembly_no_worktree_holds_reads_in_its_main_with_why() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    yard.git = main_reading(&yard);
    let served = serving(&yard);
    let subs = subs_of(&yard, &served);
    assert_eq!(subs[0]["found"], false, "{subs}");
    let why = subs[0]["why"].as_str().unwrap_or_default();
    assert!(why.contains(&format!("no worktree on `{SUB}`")), "{why}");
    assert_eq!(subs[0].get("state"), None);
    drop(sub);
}

#[test]
fn a_shipped_sub_assembly_reads_in_its_main_as_shipped_with_its_pull_request_and_its_merge_commit()
{
    let mut yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    yard.git = main_git(&yard, &[(&sub, SUB)]);
    let served = serving(&yard);
    let subs = subs_of(&yard, &served);
    let first = &subs[0];
    assert_eq!(first["state"], "shipped", "{subs}");
    assert_eq!(first["merged"], json!({"commit": MERGE}));
    assert_eq!(
        first["pull"],
        json!({"number": 8, "state": "merged", "url": URL})
    );
    assert_eq!(first.get("behind"), None, "a shipped one is behind nothing");
}
