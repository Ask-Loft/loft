//! A main Assembly shipped with `loft yard assembly ship` on its sub-assemblies' merges, with no
//! pull request of its own, once the person approves its ship request and its branch holds no
//! commit its base lacks: the ship names each sub-assembly merged with its merge commit and each
//! dropped with its drop, and a read gives the main as shipped. An Assembly with no split, a
//! branch holding a commit its base lacks, a sub-assembly neither shipped nor dropped and a ship
//! request not approved are refused by name, and no file changes in either worktree.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::{SERVED, SUB, main_planned, path, run};
use super::{AGENT, MERGE, main_git, merged_in, read_in, sub_at_ship, sub_started};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};
use crate::yard::assembly::endings::approved_to_ship;
use crate::yard::assembly::{STARTED, approve, commit, gated, moving, prove};

/// The person's reason for dropping Share it.
const REASON: &str = "Sharing waits for accounts.";

/// A commit of the main's branch that its base lacks.
const AHEAD: &str = "a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4";

/// `loft yard assembly ship` as the main's agent, `s1`, in the main's worktree, with git answering
/// from `git`: its exit status and document.
fn shipped(yard: &Yard, git: &GitScenario) -> (Option<i32>, Value) {
    let tree = path(&yard.scratch);
    let args = ["assembly", "ship", "--session", "s1", "--tree", &tree];
    let output = run(yard, git, &args);
    (output.status.code(), document("assembly-ship", &output))
}

/// git as the main's worktree sees it, beside the worktree of each of `others`, its base `develop`
/// left where the main's branch started, so that the branch holds the commits made since.
fn level_git(yard: &Yard, others: &[(&Scratch, &str)]) -> GitScenario {
    main_git(yard, others).base("refs/heads/develop", STARTED)
}

/// `batch`, written by the main's agent; it is written.
fn main_wrote(yard: &Yard, batch: &str, extra: &[&str]) {
    let written = yard.write("s1", batch, extra);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// The main of [`main_planned`] whose Keep a shelf merged, recorded by its own agent, and whose
/// Share it the main dropped for [`REASON`], its own task done, its proof recorded at QA and its
/// ship request approved by the person: the main, and Keep a shelf's worktree with its git.
fn main_at_ship() -> (Yard, Scratch, GitScenario) {
    let yard = main_planned();
    let (sub, sub_git) = sub_at_ship(&yard);
    let (code, merged) = merged_in(&yard, &sub_git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{merged}");
    let built = json!([
        {"id": "share", "kind": "task", "stage": "build", "title": "share", "state": "dropped",
         "reason": REASON, "subAssembly": 2, "serves": [SERVED]},
        {"id": "launch", "kind": "task", "stage": "build", "title": "launch", "state": "done"},
        {"id": "build", "kind": "stage", "title": "build", "status": "done"}
    ]);
    main_wrote(&yard, &built.to_string(), &[]);
    prove(&yard);
    main_wrote(
        &yard,
        &gated("ship-request", "ship", "ship-approved"),
        &["--send"],
    );
    approve(&yard, "ship-request");
    main_wrote(&yard, &moving("qa", "ship"), &[]);
    (yard, sub, sub_git)
}

#[test]
fn a_main_ships_on_its_sub_assemblies_merges_naming_each_merge_and_each_drop() {
    let (yard, sub, sub_git) = main_at_ship();
    let (code, shipped) = shipped(&yard, &level_git(&yard, &[]));
    assert_eq!(code, Some(0), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    assert_eq!(shipped["assembly"]["state"], "shipped");
    let key = read_in(&yard, &sub_git, (&sub, AGENT))["yardLog"]["key"].clone();
    let ended = json!([
        {"number": 1, "name": "Keep a shelf", "key": key, "ended": "merged", "commit": MERGE},
        {"number": 2, "name": "Share it", "ended": "dropped", "reason": REASON}
    ]);
    assert_eq!(shipped["shipped"], json!({ "subAssemblies": ended }));
    let read = yard.read("s1", &[]);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["shipped"]["subAssemblies"], ended, "{assembly}");
    assert_eq!(assembly["shipped"]["act"]["revision"], read["revision"]);
    assert_eq!(assembly["shippedAt"], assembly["shipped"]["act"]["at"]);
    let record = yard.home_file(&format!(
        "shipped/{}.json",
        read["yardLog"]["key"].as_str().unwrap()
    ));
    assert_eq!(record["main"], true, "{record}");
}

#[test]
fn a_main_shipped_on_its_sub_assemblies_merges_closes_its_stages_still_open() {
    let (yard, _, _) = main_at_ship();
    let (code, shipped) = shipped(&yard, &level_git(&yard, &[]));
    assert_eq!(code, Some(0), "{shipped}");
    let read = yard.read("s1", &[]);
    let statuses: Vec<(&str, &str)> = (read["stages"].as_array().unwrap().iter())
        .map(|stage| {
            let status = stage["version"]["body"]["status"].as_str().unwrap();
            (stage["id"].as_str().unwrap(), status)
        })
        .collect();
    let ship = statuses.iter().find(|(id, _)| *id == "ship");
    assert_eq!(ship, Some(&("ship", "done")), "{statuses:?}");
    assert!(
        statuses.iter().all(|(_, status)| *status != "active"),
        "{statuses:?}"
    );
}

#[test]
fn a_read_of_a_main_shipped_on_its_sub_assemblies_merges_gives_it_as_shipped_with_no_pull_request()
{
    let (yard, _, _) = main_at_ship();
    let (code, shipped) = shipped(&yard, &level_git(&yard, &[]));
    assert_eq!(code, Some(0), "{shipped}");
    let read = yard.read("s1", &[]);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("station").is_none(), "{assembly}");
    assert_eq!(assembly["pulls"], json!([]));
    assert!(assembly.get("merged").is_none(), "{assembly}");
    assert!(read["yardLog"]["closed"].is_object(), "{read}");
    let last = assembly["cycles"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["end"]["how"], "merged", "{last}");
    let written = yard.write("s1", &moving("ship", "qa"), &[]);
    assert_eq!(written["errors"][0]["kind"], "closed", "{written}");
}

#[test]
fn a_main_is_refused_naming_its_gate_each_commit_its_base_lacks_and_each_unfinished_sub_assembly() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard);
    commit(
        &mut yard,
        AHEAD,
        1_700_000_100,
        "Fix the shelf",
        "src/shelf.rs",
    );
    let git = level_git(&yard, &[(&sub, SUB)]);
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let (code, refused) = shipped(&yard, &git);
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["outcome"], "refused");
    let errors = refused["errors"].as_array().unwrap();
    let kinds: Vec<&str> = errors.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["gate", "ahead", "sub-assembly", "sub-assembly"]);
    let said = |at: usize| errors[at]["message"].as_str().unwrap();
    assert!(said(0).contains("`ship-approved`"), "{}", said(0));
    assert!(said(1).contains(AHEAD), "{}", said(1));
    assert!(said(1).contains("by pull request"), "{}", said(1));
    assert!(said(2).contains("\"Keep a shelf\""), "{}", said(2));
    assert!(said(3).contains("\"Share it\""), "{}", said(3));
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed");
}

#[test]
fn an_assembly_with_no_split_is_refused_saying_to_ship_it_by_pull_request() {
    let yard = approved_to_ship();
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = shipped(&yard, &yard.git.clone().base("refs/heads/develop", STARTED));
    assert_eq!(code, Some(1), "{refused}");
    let errors = refused["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{refused}");
    assert_eq!(errors[0]["kind"], "split");
    let message = errors[0]["message"].as_str().unwrap();
    assert!(message.contains("ship it by pull request"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}
