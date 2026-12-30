//! Shipping an Assembly through the commands: the agent records with `loft yard assembly pr` the
//! pull request of the ship request the person approved, as it read it from the forge; a merged
//! one, with its merge commit, ships the Assembly, as the base branch holding its Yard Log does.
//! A shipped Assembly is at no station, takes no write but its merge, the closing of its open pull
//! request, which records a merge made by hand, and its publish, and reads as not yet published
//! until a publish is recorded.

use serde_json::json;
use software_plant::Clock;

use super::{
    approved_to_ship, at_qa, dropped, fast_forwarded, last_cycle, merged_by, merged_into_base, pr,
    read_at, recorded, says_shipped,
};
use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{ASK_AT_ORDER, STARTED, assembly, gate_states};

/// The address of the pull request [`pr`] records.
const URL: &str = "https://forge.example/shelf/pull/7";

/// A write to a shipped Assembly is refused, says that it is shipped, and changes no file.
fn refused_as_shipped(yard: &Yard) {
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1"], ASK_AT_ORDER);
    assert_eq!(output.status.code(), Some(1));
    says_shipped(&document("write", &output));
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
    assert_eq!(recorded["assembly"]["state"], "at work");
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
fn a_pull_request_recorded_before_the_ship_request_is_approved_is_refused_and_changes_nothing() {
    let yard = at_qa();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["outcome"], "refused");
    assert_eq!(refused["errors"][0]["kind"], "gate", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    let before = snapshot(&yard.scratch.0);
    let merge = ["--merge-commit", "m5m5m5m"];
    for (state, extra) in [("open", &[][..]), ("closed", &[]), ("merged", &merge)] {
        let (output, refused) = pr(&yard, state, extra);
        assert_eq!(output.status.code(), Some(1), "{state}");
        assert_eq!(refused["errors"][0]["kind"], "closed", "{state}: {refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("takes no pull request"),
            "{state}: {message}"
        );
        assert!(!message.contains("once it is merged"), "{state}: {message}");
        assert!(
            snapshot(&yard.scratch.0) == before,
            "{state}: a file changed"
        );
    }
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
    assert_eq!(merged["source"], "forge");
    assert!(
        gate_states(assembly)
            .iter()
            .all(|(_, state)| state == "passed")
    );
    let last = last_cycle(&read);
    assert_eq!(last["end"]["how"], "merged", "{last}");
    assert_eq!(assembly["published"], false);
    refused_as_shipped(&yard);
    let (output, again) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(again["errors"][0]["kind"], "shipped", "{again}");
}

#[test]
fn an_assembly_whose_agent_closed_yard_log_with_its_pull_request_open_ships_on_its_merge() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    let closed = yard.read("s1", &[])["yardLog"]["closed"].clone();
    let before = snapshot(&yard.scratch.0);
    for state in ["closed", "open"] {
        let (output, refused) = pr(&yard, state, &[]);
        assert_eq!(output.status.code(), Some(1), "{state}");
        assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("takes the record of the merge alone"),
            "{message}"
        );
    }
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refusal changed a file"
    );
    let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m5m5m5m"]);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    let read = yard.read("s1", &[]);
    assert_eq!(
        read["yardLog"]["closedBy"], "agent",
        "the agent's close is kept"
    );
    assert_eq!(read["yardLog"]["closed"], closed);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "m5m5m5m");
    assert_eq!(assembly["merged"]["source"], "forge");
    assert_eq!(last_cycle(&read)["end"]["how"], "merged");
}

#[test]
fn the_briefing_of_yard_log_an_agent_closed_while_its_assembly_waits_for_its_merge_says_to_record_it()
 {
    let briefing = |yard: &Yard| {
        let context = yard.read("s1", &["--context"])["context"].clone();
        context["text"].as_str().unwrap().to_owned()
    };
    let waits = "the Assembly waits for its merge: once its pull request is merged, record it as \
                 merged, with its merge commit, which closed Yard Log still takes";
    let takes_nothing = "Yard Log is closed: it takes no more writes";
    let before_approval = at_qa();
    assert!(
        before_approval
            .run(&["close", "--session", "s1"])
            .status
            .success()
    );
    let text = briefing(&before_approval);
    assert!(
        text.contains(takes_nothing) && !text.contains(waits),
        "{text}"
    );
    let dropped_after_approval = approved_to_ship();
    let (output, drop) = dropped(&dropped_after_approval, &["The shelf is no longer wanted."]);
    assert!(output.status.success(), "{drop}");
    let text = briefing(&dropped_after_approval);
    assert!(
        text.contains(takes_nothing) && !text.contains(waits),
        "dropped: {text}"
    );
    let mut waiting = [approved_to_ship(), approved_to_ship()];
    for yard in &waiting {
        pr(yard, "open", &[]);
    }
    let to_build = ["--to", "build", "--reason", "Review found a gap."];
    let args = [&["assembly", "back", "--session", "s1"], &to_build[..]].concat();
    assert!(waiting[1].run(&args).status.success(), "sent back");
    for yard in &mut waiting {
        assert!(yard.run(&["close", "--session", "s1"]).status.success());
        let text = briefing(yard);
        assert!(
            text.contains(waits) && !text.contains(takes_nothing),
            "{text}"
        );
        let (output, shipped) = pr(yard, "merged", &["--merge-commit", "m5m5m5m"]);
        assert!(output.status.success(), "{shipped}");
        let text = briefing(yard);
        assert!(text.contains(takes_nothing), "once shipped: {text}");
    }
}

#[test]
fn an_assembly_its_base_branch_holds_reads_as_shipped_and_not_yet_published() {
    let mut yard = approved_to_ship();
    pr(&yard, "open", &[]);
    assert_eq!(assembly(&yard)["state"], "at work");
    merged_into_base(&mut yard);
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("station").is_none(), "{assembly}");
    assert_eq!(assembly["published"], false);
    refused_as_shipped(&yard);
    // It takes no pull request but the one recorded as open, and that one only as it ended.
    let another = ["--number", "8", "--state", "closed", "--url", URL];
    let before = snapshot(&yard.scratch.0);
    for (output, refused) in [pr(&yard, "open", &[]), recorded(&yard, &another)] {
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(refused["errors"][0]["kind"], "shipped", "{refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains("its open pull request"), "{message}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let (output, merged) = pr(&yard, "merged", &["--merge-commit", "m4m4m4m"]);
    assert!(output.status.success(), "{merged}");
    assert_eq!(merged["outcome"], "shipped");
}

/// An Assembly at Ship whose agent recorded its pull request as open 100 seconds in, its last
/// change.
fn with_its_pull_request_open() -> Yard {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 100);
    let (output, opened) = pr(&yard, "open", &[]);
    assert!(output.status.success(), "{opened}");
    yard
}

#[test]
fn closing_the_pull_request_of_an_assembly_merged_by_hand_records_the_merge_the_base_branch_shows()
{
    let mut yard = with_its_pull_request_open();
    merged_by(&mut yard, "4d4d4d4", EPOCH + 500);
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let (output, closed) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{closed}");
    assert_eq!(closed["outcome"], "recorded", "{closed}");
    assert_eq!(closed["pull"]["state"], "closed", "{closed}");
    assert_eq!(closed["assembly"]["state"], "shipped", "{closed}");
    let read = read_at(&mut yard, 9_000);
    assert_eq!(
        read["revision"], closed["revision"],
        "one write records both"
    );
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    let assembly = &read["yardLog"]["assembly"];
    let merged = &assembly["merged"];
    assert_eq!(merged["commit"], "4d4d4d4", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:08:20Z");
    assert_eq!(merged["source"], "base");
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert_eq!(ship["atWork"], 500, "the figures stop at the merge");
    let (output, again) = pr(&yard, "closed", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(again["errors"][0]["kind"], "shipped", "{again}");
}

#[test]
fn closing_a_pull_request_after_a_fast_forward_dates_the_merge_by_the_change_before_the_closing() {
    let mut yard = with_its_pull_request_open();
    fast_forwarded(&mut yard, ("a0a0a0a", EPOCH - 100), STARTED);
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let (output, closed) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{closed}");
    let read = read_at(&mut yard, 9_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:01:40Z");
    assert_eq!(last_cycle(&read)["atWork"], 100);
}

#[test]
fn a_pull_request_closed_after_the_merge_was_recorded_leaves_that_merge_as_it_was() {
    let mut yard = with_its_pull_request_open();
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    merged_by(&mut yard, "4d4d4d4", EPOCH + 500);
    let before = read_at(&mut yard, 900);
    let held = &before["yardLog"]["assembly"];
    assert_eq!(held["merged"]["commit"], "4d4d4d4", "{held}");
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let (output, closed) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{closed}");
    let after = read_at(&mut yard, 9_000);
    let assembly = &after["yardLog"]["assembly"];
    assert_eq!(assembly["pulls"][1]["state"], "closed", "{assembly}");
    assert_eq!(assembly["merged"], held["merged"]);
    assert_eq!(assembly["cycles"], held["cycles"]);
    assert_eq!(after["yardLog"]["closed"], before["yardLog"]["closed"]);
    assert_eq!(after["yardLog"]["closedBy"], "agent");
}

#[test]
fn the_closing_of_a_shipped_assembly_s_pull_request_says_that_the_assembly_is_shipped() {
    let mut yard = with_its_pull_request_open();
    merged_by(&mut yard, "4d4d4d4", EPOCH + 500);
    let args = [
        &["yard", "assembly", "pr", "--session", "s1", "--url", URL][..],
        &["--number", "7", "--state", "closed"],
    ];
    let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
    let output = command.args(args.concat()).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let said = String::from_utf8(output.stdout).unwrap();
    let words = "Recorded the shipped Assembly's pull request #7 as closed; ";
    assert!(said.starts_with(words), "{said}");
}
