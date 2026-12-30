//! What the page server lists of a tree's Assemblies: each apart from the plain Yard Logs, by its
//! name and where it stands, whichever branch the tree is on, the latest started first.

use serde_json::Value;
use software_plant::{Clock, GitScenario};

use super::endings::merged_into_base;
use super::{ASK_AT_ORDER, start, started};
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::yard::{ASK, BRANCH, EPOCH_TEXT, Yard};

/// What the page server lists of `yard`'s only tree.
fn listed(yard: &Yard) -> Value {
    let served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    served.get("/api/trees").json()
}

/// `yard` on `branch`, at `at` seconds past [`EPOCH`].
fn moved_to(yard: &mut Yard, branch: &str, at: u64) {
    yard.git = GitScenario::clean_on(branch)
        .with_config("user.name", "Ada Reader")
        .with_config("user.email", "ada@example.com");
    yard.clock = Clock::fixed(EPOCH + at);
}

#[test]
fn an_assembly_at_work_is_listed_with_its_tree_by_its_name_and_its_station_apart_from_the_plain_logs()
 {
    let yard = started();
    let listing = listed(&yard);
    let tree = &listing["repositories"][0]["trees"][0];
    let assembly = &tree["assemblies"][0];
    assert_eq!(assembly["branch"], BRANCH, "{listing}");
    assert_eq!(assembly["assembly"]["name"], BRANCH);
    assert_eq!(assembly["assembly"]["station"], "order");
    assert_eq!(assembly["assembly"]["stationTitle"], "Intent");
    assert_eq!(assembly["assembly"]["state"], "at work");
    let key = assembly["key"].as_str().unwrap();
    assert_eq!(
        assembly["assembly"]["short"],
        key[key.len() - 6..],
        "{assembly}"
    );
    assert_eq!(tree["logs"].as_array().map(Vec::len), Some(0), "{tree}");
    assert_eq!(listing["repositories"][0]["inherited"], 0);
}

#[test]
fn an_assembly_that_waits_on_the_person_lists_how_many_answers_it_waits_for() {
    let yard = started();
    let sent = yard.write("s1", ASK_AT_ORDER, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let listing = listed(&yard);
    let assembly = &listing["repositories"][0]["trees"][0]["assemblies"][0]["assembly"];
    assert_eq!(assembly["state"], "waits on you", "{listing}");
    assert_eq!(assembly["waiting"], 1);
    assert_eq!(
        listing["count"], 1,
        "what it waits for is listed above the trees"
    );
}

#[test]
fn an_assembly_its_base_branch_holds_is_listed_as_shipped_waiting_for_nothing_and_not_at_work() {
    let mut yard = started();
    yard.write("s1", ASK_AT_ORDER, &["--send"]);
    yard.heard(&[("s1", EPOCH_TEXT)]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let entry = |listing: &Value| listing["repositories"][0]["trees"][0]["assemblies"][0].clone();
    let before = served.get("/api/trees").json();
    assert_eq!(
        entry(&before)["assembly"]["state"],
        "waits on you",
        "{before}"
    );
    assert_eq!(entry(&before)["running"], true, "{before}");
    drop(served);
    // The merge changes no file of the Yard Log: only git knows of it.
    merged_into_base(&mut yard);
    let listing = listed(&yard);
    let shipped = entry(&listing);
    assert_eq!(shipped["assembly"]["state"], "shipped", "{listing}");
    assert_eq!(shipped["assembly"]["waiting"], 0);
    assert_eq!(shipped["assembly"].get("station"), None, "{shipped}");
    assert_eq!(shipped["waiting"], 0);
    assert_eq!(shipped["running"], false);
    assert_eq!(listing["count"], 0, "{listing}");
}

#[test]
fn the_list_asks_git_of_an_assembly_s_merge_again_only_once_its_base_or_its_own_branch_moves() {
    let mut yard = started();
    let apart = yard.git.clone();
    merged_into_base(&mut yard);
    let merged = yard.git.clone();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    // What the running page server lists once git answers as `git` does, with those tips.
    let state = |git: &GitScenario, base: &str, own: &str| {
        let git = git.clone().with_branch("develop");
        let git = git.at_tip("develop", base).at_tip(BRANCH, own);
        yard.scratch.command(Some(&git), &yard.clock);
        let listing = served.get("/api/trees").json();
        listing["repositories"][0]["trees"][0]["assemblies"][0]["assembly"]["state"].clone()
    };
    assert_eq!(state(&apart, "d1d1d1d", "a1a1a1a"), "at work");
    assert_eq!(state(&merged, "d1d1d1d", "a1a1a1a"), "at work", "no move");
    assert_eq!(state(&merged, "2e2e2e2", "a1a1a1a"), "shipped");
    assert_eq!(state(&apart, "2e2e2e2", "a1a1a1a"), "shipped", "no move");
    assert_eq!(state(&apart, "2e2e2e2", "a2a2a2a"), "at work");
}

#[test]
fn an_assembly_its_agent_closed_before_the_merge_is_listed_as_shipped() {
    let mut yard = started();
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    merged_into_base(&mut yard);
    let listing = listed(&yard);
    let entry = &listing["repositories"][0]["trees"][0]["assemblies"][0];
    assert_eq!(entry["assembly"]["state"], "shipped", "{listing}");
}

#[test]
fn the_assemblies_a_tree_holds_are_listed_whichever_branch_it_is_on_the_latest_started_first() {
    let mut yard = started();
    moved_to(&mut yard, "feat/second", 60);
    let (output, second) = start(&yard, &["--name", "Second"]);
    assert!(output.status.success(), "{second}");
    moved_to(&mut yard, "main", 120);
    yard.write("s1", ASK, &[]);
    let listing = listed(&yard);
    let tree = &listing["repositories"][0]["trees"][0];
    let names: Vec<&str> = tree["assemblies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["assembly"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Second", BRANCH], "{listing}");
    let logs = tree["logs"].as_array().unwrap();
    assert_eq!(logs.len(), 1, "{tree}");
    assert_eq!(logs[0]["branch"], "main");
    assert_eq!(
        listing["repositories"][0]["inherited"], 0,
        "an Assembly on another branch is not an inherited Yard Log"
    );
}

#[test]
fn an_assembly_is_listed_with_its_label_once_a_publish_writes_its_labels_file() {
    let yard = started();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let label_of = |listing: &Value| {
        listing["repositories"][0]["trees"][0]["assemblies"][0]["assembly"]["label"].clone()
    };
    assert_eq!(label_of(&served.get("/api/trees").json()), Value::Null);
    let key = yard.read("s1", &[])["yardLog"]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let labels = format!("format: yardlabels/1\nassembly: {key}\nlabel: A-3\n");
    std::fs::write(yard.folder(BRANCH).join("labels.yaml"), labels).unwrap();
    // The root is unchanged: the list reads the Assembly again for its labels file alone.
    let listing = served.get("/api/trees").json();
    assert_eq!(label_of(&listing), "A-3", "{listing}");
    assert_eq!(yard.read("s1", &[])["yardLog"]["assembly"]["label"], "A-3");
}
