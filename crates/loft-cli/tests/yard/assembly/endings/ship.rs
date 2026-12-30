//! Shipping an Assembly through the commands: the agent records with `loft yard assembly pr` the
//! pull request of the ship request the person approved, as it read it from the forge; while it is
//! open the Assembly waits on the person's merge, and a merged one, with its merge commit, ships
//! the Assembly, as the base branch holding its Yard Log does.
//! A shipped Assembly is at no station, takes no write but its merge and its publish, and reads
//! as not yet published until a publish is recorded.

use serde_json::json;

use super::{approved_to_ship, at_qa, merged_into_base, pr, recorded};
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{ASK_AT_ORDER, assembly, gate_states};

/// The address of the pull request [`pr`] records.
const URL: &str = "https://forge.example/shelf/pull/7";

/// A write to a shipped Assembly is refused, says that it is shipped, and changes no file.
fn refused_as_shipped(yard: &Yard) {
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1"], ASK_AT_ORDER);
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("the Assembly is shipped"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_read_gives_the_pull_request_and_a_later_record_replaces_its_state_keeping_the_earlier() {
    let yard = approved_to_ship();
    let (output, recorded) = pr(&yard, "open", &["--commit", "c1c1c1c"]);
    assert!(output.status.success(), "{recorded}");
    assert_eq!(recorded["outcome"], "recorded");
    let request = block(&yard.read("s1", &[]), "ship-request")["key"].clone();
    assert_eq!(recorded["pull"]["request"], request, "{recorded}");
    assert_eq!(recorded["pull"]["commit"], "c1c1c1c");
    assert_eq!(recorded["assembly"]["state"], "waits on you");
    pr(&yard, "closed", &[]);
    let assembly = assembly(&yard);
    let pulls = assembly["pulls"].as_array().unwrap();
    let states: Vec<_> = pulls.iter().map(|pull| pull["state"].clone()).collect();
    assert_eq!(states, [json!("open"), json!("closed")]);
    let latest = pulls.last().unwrap();
    assert_eq!(latest["url"], URL);
    assert_eq!(latest["number"], 7);
    // Whatever its pull request's state, an Assembly whose merge is not known stays at Ship.
    assert_eq!(assembly["station"], "ship");
    assert_eq!(assembly["state"], "at work");
}

#[test]
fn a_read_of_an_assembly_waiting_on_the_merge_of_its_pull_request_says_so_with_its_address() {
    let yard = approved_to_ship();
    assert_eq!(assembly(&yard).get("awaitsMerge"), None);
    pr(&yard, "open", &[]);
    let waits = assembly(&yard);
    assert_eq!(
        (&waits["state"], &waits["waiting"]),
        (&json!("waits on you"), &json!(0))
    );
    assert_eq!(waits["awaitsMerge"]["url"], URL, "{waits}");
    assert_eq!(waits["awaitsMerge"]["number"], 7);
    pr(&yard, "closed", &[]);
    assert_eq!(assembly(&yard).get("awaitsMerge"), None);
}

#[test]
fn a_pull_request_recorded_before_the_ship_request_is_approved_is_refused_and_changes_nothing() {
    let yard = at_qa();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["outcome"], "refused");
    assert_eq!(refused["errors"][0]["kind"], "gate", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_merge_the_forge_reports_after_a_return_from_ship_ships_the_assembly_from_that_station() {
    let yard = approved_to_ship();
    let args = ["assembly", "back", "--session", "s1", "--to", "order"];
    let output = yard.run(&[&args[..], &["--reason", "Wider."]].concat());
    assert!(output.status.success(), "{}", stderr(&output));
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "gate", "{refused}");
    let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m3m3m3m"]);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "shipped");
    assert_eq!(assembly["merged"]["station"], "order", "{assembly}");
    let cycles = assembly["cycles"].as_array().unwrap();
    let last = cycles.last().unwrap();
    assert_eq!(last["station"], "order", "{last}");
    assert_eq!(last["end"]["how"], "merged", "{last}");
}

#[test]
fn a_pull_request_recorded_without_what_its_state_needs_is_refused_naming_it_and_changes_nothing() {
    let yard = approved_to_ship();
    let before = snapshot(&yard.scratch.0);
    let commit = ["--commit", "c1c1c1c"];
    for (url, number, state, extra, missing) in [
        (URL, "7", "open", &[][..], "commit"),
        (URL, "7", "open", &["--commit", " "], "commit"),
        (" ", "7", "open", &commit, "url"),
        (URL, "0", "open", &commit, "number"),
        (URL, "7", "merged", &commit, "merge-commit"),
    ] {
        let named = ["--url", url, "--number", number, "--state", state];
        let (output, refused) = recorded(&yard, &[&named[..], extra].concat());
        assert_eq!(output.status.code(), Some(1), "{missing}");
        assert_eq!(refused["outcome"], "refused", "{refused}");
        assert_eq!(refused["errors"][0]["kind"], missing, "{refused}");
        assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    }
}

#[test]
fn a_pull_request_whose_address_is_no_web_address_is_refused_naming_it_and_changes_nothing() {
    let yard = approved_to_ship();
    let before = snapshot(&yard.scratch.0);
    for url in [
        "javascript:alert(document.domain)",
        "data:text/html,<script>alert(1)</script>",
        "//forge.example/shelf/pull/7",
    ] {
        let named = ["--url", url, "--number", "7", "--state", "open"];
        let (output, refused) = recorded(&yard, &[&named[..], &["--commit", "c1c1c1c"]].concat());
        assert_eq!(output.status.code(), Some(1), "{url}");
        assert_eq!(refused["errors"][0]["kind"], "url", "{refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains("`http` or `https`"), "{message}");
        assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    }
}

#[test]
fn a_pull_request_s_state_is_read_in_capitals_and_any_but_the_three_is_refused_naming_them() {
    let yard = approved_to_ship();
    let before = snapshot(&yard.scratch.0);
    let named = [
        "assembly",
        "pr",
        "--session",
        "s1",
        "--url",
        URL,
        "--number",
        "7",
    ];
    let output = yard.run(&[&named[..], &["--state", "draft"]].concat());
    assert_eq!(output.status.code(), Some(2));
    let said = stderr(&output);
    assert!(said.contains("open, closed, merged"), "{said}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let (_, opened) = pr(&yard, "OPEN", &["--commit", "c1c1c1c"]);
    assert_eq!(opened["pull"]["state"], "open", "{opened}");
    let (output, shipped) = pr(&yard, "MERGED", &["--merge-commit", "m3m3m3m"]);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    assert_eq!(shipped["pull"]["state"], "merged", "{shipped}");
    assert_eq!(assembly(&yard)["state"], "shipped");
}

#[test]
fn a_merged_pull_request_ships_the_assembly_at_no_station_with_every_gate_passed() {
    let yard = approved_to_ship();
    let (output, refused) = pr(&yard, "merged", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "merge-commit", "{refused}");
    let at = [
        "--merge-commit",
        "m3m3m3m",
        "--merged-at",
        "2026-01-02T00:00:00Z",
    ];
    let (output, shipped) = pr(&yard, "merged", &at);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    assert_eq!(shipped["assembly"]["state"], "shipped");
    let read = yard.read("s1", &[]);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped");
    assert!(assembly.get("station").is_none(), "{assembly}");
    let merged = &assembly["merged"];
    assert_eq!(merged["commit"], "m3m3m3m", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-02T00:00:00Z");
    assert_eq!(assembly["shippedAt"], "2026-01-02T00:00:00Z");
    assert_eq!(merged["source"], "forge");
    assert!(
        gate_states(assembly)
            .iter()
            .all(|(_, state)| state == "passed")
    );
    let last = assembly["cycles"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["end"]["how"], "merged", "{last}");
    assert_eq!(assembly["published"], false);
    refused_as_shipped(&yard);
    let (output, again) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(again["errors"][0]["kind"], "shipped", "{again}");
}

/// The tasks of Ship left to do: one under way and one not started.
const SHIP_TASKS: &str = r#"[
  {"id": "push", "kind": "task", "stage": "ship", "title": "Push", "state": "active"},
  {"id": "pull-base", "kind": "task", "stage": "ship", "title": "Pull the base", "state": "open"}
]"#;

/// The status of each stage, and the state and the reason of each task, as session `s1` reads
/// them.
fn closings(yard: &Yard) -> Vec<(String, String, Option<String>)> {
    let read = yard.read("s1", &[]);
    let mut found = Vec::new();
    for stage in read["stages"].as_array().unwrap() {
        let blocks = stage["blocks"].as_array().unwrap().iter();
        for block in std::iter::once(stage).chain(blocks) {
            let body = &block["version"]["body"];
            if let Some(state) = body["status"].as_str().or(body["state"].as_str()) {
                let reason = body["reason"].as_str().map(ToOwned::to_owned);
                found.push((
                    block["id"].as_str().unwrap().to_owned(),
                    state.to_owned(),
                    reason,
                ));
            }
        }
    }
    found
}

#[test]
fn a_merge_closes_the_stages_and_tasks_still_open_and_the_base_holding_it_reads_them_alike() {
    let mut by_base = approved_to_ship();
    let written = by_base.write("s1", SHIP_TASKS, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let by_merge = approved_to_ship();
    by_merge.write("s1", SHIP_TASKS, &[]);
    let (output, shipped) = pr(&by_merge, "merged", &["--merge-commit", "m3m3m3m"]);
    assert!(output.status.success(), "{shipped}");
    merged_into_base(&mut by_base);
    for yard in [&by_merge, &by_base] {
        let closings = closings(yard);
        let of = |id: &str| {
            closings
                .iter()
                .find(|(found, ..)| found == id)
                .unwrap()
                .clone()
        };
        assert_eq!(of("ship").1, "done");
        assert_eq!(of("push").1, "done");
        let reason = Some("The Assembly shipped.".to_owned());
        assert_eq!(
            of("pull-base"),
            ("pull-base".to_owned(), "dropped".to_owned(), reason)
        );
        let active = closings.iter().find(|(_, state, _)| state == "active");
        assert_eq!(active, None, "{closings:?}");
    }
}

#[test]
fn an_assembly_its_base_branch_holds_reads_as_shipped_and_not_yet_published() {
    let mut yard = approved_to_ship();
    pr(&yard, "open", &[]);
    assert_eq!(assembly(&yard)["state"], "waits on you");
    merged_into_base(&mut yard);
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("station").is_none(), "{assembly}");
    assert_eq!(assembly["published"], false);
    refused_as_shipped(&yard);
    let (output, refused) = pr(&yard, "closed", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "shipped", "{refused}");
    // The record of its merge is the one it still takes.
    let (output, merged) = pr(&yard, "merged", &["--merge-commit", "m4m4m4m"]);
    assert!(output.status.success(), "{merged}");
    assert_eq!(merged["outcome"], "shipped");
}

#[test]
fn a_merge_recorded_in_yard_log_of_the_fourth_format_upgrades_it_and_leaves_it_readable() {
    let yard = approved_to_ship();
    yard.reformat("feature", "yardlog/4");
    let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m3m3m3m"]);
    assert!(output.status.success(), "{shipped}");
    let read = yard.run(&["read", "--session", "s1"]);
    assert!(read.status.success(), "{}", stderr(&read));
    let read = document("read", &read);
    assert_eq!(read["yardLog"]["format"], "yardlog/5", "{read}");
    assert_eq!(read["yardLog"]["assembly"]["state"], "shipped", "{read}");
    assert_eq!(read["yardLog"]["assembly"]["merged"]["station"], "ship");
}
