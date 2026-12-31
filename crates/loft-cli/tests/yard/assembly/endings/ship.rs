//! Shipping an Assembly through the commands: the agent records with `loft yard assembly pr` the
//! pull request of the ship request the person approved, as it read it from the forge; a merged
//! one, with its merge commit, ships the Assembly, as the base branch holding its Yard Log does.
//! Yard Log its agent closed takes the end of its open pull request, its merge or its closing, and
//! the merge of one recorded as closed, and each session is told what it still takes. A shipped
//! Assembly is at no station, takes no write but its merge, the closing of its open pull request,
//! which records a merge made by hand, and its publish, and reads as not yet published until a
//! publish is recorded.

use serde_json::json;
use software_plant::Clock;

use super::{
    approved_to_ship, at_qa, back, closed, closed_refusal, dropped, fast_forwarded, last_cycle,
    merged_by, merged_into_base, pr, read_at, recorded, says_shipped, takes_no_pull_request,
};
use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{ASK_AT_ORDER, STARTED, assembly, gate_states, started};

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
    closed(&yard);
    takes_no_pull_request(&yard);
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
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = dropped(&yard, &["Not wanted."]);
    assert_eq!(output.status.code(), Some(1));
    says_shipped(&refused);
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn an_assembly_whose_agent_closed_yard_log_with_its_pull_request_open_ships_on_its_merge() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    closed(&yard);
    let closed = yard.read("s1", &[])["yardLog"]["closed"].clone();
    refused_as_closed(&yard, "open");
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

/// The pull request in `state` is refused by the Yard Log of `yard`, which its agent closed; the
/// refusal says what that Yard Log takes, and changes no file.
fn refused_as_closed(yard: &Yard, state: &str) {
    let message = closed_refusal(yard, state, &[]);
    let taken = "Yard Log is closed, and takes only the record of the merge or the closing of a \
                 pull request recorded as `open`";
    assert!(message.contains(taken), "{message}");
}

#[test]
fn an_open_pull_request_the_forge_closed_is_recorded_in_yard_log_its_agent_closed_keeping_the_close()
 {
    let mut yard = approved_to_ship();
    pr(&yard, "open", &[]);
    closed(&yard);
    let before = yard.read("s1", &[]);
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let (output, recorded) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{recorded}");
    assert_eq!(recorded["outcome"], "recorded", "{recorded}");
    assert_eq!(recorded["pull"]["state"], "closed", "{recorded}");
    let after = yard.read("s1", &[]);
    let assembly = &after["yardLog"]["assembly"];
    assert_eq!(assembly["pulls"][1]["state"], "closed", "{assembly}");
    assert_eq!(assembly["station"], "ship", "{assembly}");
    assert!(last_cycle(&after).get("end").is_none(), "{assembly}");
    assert_eq!(after["yardLog"]["closedBy"], "agent");
    assert_eq!(after["yardLog"]["closed"], before["yardLog"]["closed"]);
    for state in ["open", "closed"] {
        refused_as_closed(&yard, state);
    }
}

/// What the briefing says of closed Yard Log whose Assembly waits for its merge.
const WAITS: &str = "the Assembly waits for its merge: once its pull request is merged, record it \
                     as merged, with its merge commit, which closed Yard Log still takes";

/// What it says there of a pull request that the forge closed without a merge.
const OR_CLOSED: &str = "Where the forge closed a pull request recorded as `open` without a merge, \
                         record it as `closed`";

/// What it adds there of the drop.
const DROPPABLE: &str = "The person can still drop the Assembly, with a reason.";

/// What it says of closed Yard Log whose Assembly has not ended and waits for no merge.
const TAKES_THE_END: &str = "Yard Log is closed, and takes only how the Assembly ends: the \
                             person's drop, with a reason, or its merge, where the person approved \
                             its ship request or for a pull request recorded before.";

/// What it says of any other closed Yard Log.
const TAKES_NOTHING: &str = "Yard Log is closed: it takes no more writes";

/// Asserts that the briefing of session `s1` in `yard` says each of `said`, and none of the other
/// lines on closed Yard Log.
fn briefed(yard: &Yard, said: &[&str]) {
    let context = yard.read("s1", &["--context"])["context"].clone();
    let text = context["text"].as_str().unwrap();
    for line in [WAITS, OR_CLOSED, DROPPABLE, TAKES_THE_END, TAKES_NOTHING] {
        assert_eq!(text.contains(line), said.contains(&line), "{line}: {text}");
    }
}

/// An Assembly whose pull request is recorded as open, sent back to Build since, its Yard Log
/// closed by its agent.
fn closed_once_sent_back() -> Yard {
    let yard = with_its_pull_request_open();
    let to_build = ["--to", "build", "--reason", "Review found a gap."];
    let (output, returned) = back(&yard, &to_build);
    assert!(output.status.success(), "{returned}");
    closed(&yard);
    yard
}

#[test]
fn the_briefing_of_yard_log_an_agent_closed_while_its_assembly_waits_for_its_merge_says_to_record_it()
 {
    let with_no_pull_request = approved_to_ship();
    closed(&with_no_pull_request);
    for yard in [with_no_pull_request, closed_once_sent_back()] {
        briefed(&yard, &[WAITS, OR_CLOSED, DROPPABLE]);
        let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m5m5m5m"]);
        assert!(output.status.success(), "{shipped}");
        briefed(&yard, &[TAKES_NOTHING]);
    }
}

#[test]
fn a_sent_back_assembly_ships_in_closed_yard_log_though_its_pull_request_was_closed_before_its_merge()
 {
    let yard = closed_once_sent_back();
    let (output, ended) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{ended}");
    let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m5m5m5m"]);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped", "{shipped}");
    let read = yard.read("s1", &[]);
    assert_eq!(read["yardLog"]["closedBy"], "agent", "the close is kept");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "m5m5m5m", "{assembly}");
}

#[test]
fn the_briefing_of_closed_yard_log_whose_assembly_waits_for_no_merge_says_it_can_still_be_dropped()
{
    let before_approval = started();
    closed(&before_approval);
    let pull_closed = approved_to_ship();
    pr(&pull_closed, "open", &[]);
    closed(&pull_closed);
    briefed(&pull_closed, &[WAITS, OR_CLOSED, DROPPABLE]);
    pr(&pull_closed, "closed", &[]);
    for yard in [before_approval, pull_closed] {
        briefed(&yard, &[TAKES_THE_END]);
        let (output, drop) = dropped(&yard, &["The shelf is no longer wanted."]);
        assert!(output.status.success(), "{drop}");
        briefed(&yard, &[TAKES_NOTHING]);
    }
}

#[test]
fn the_briefing_of_closed_yard_log_whose_assembly_has_ended_asks_for_no_merge_and_no_drop() {
    // The base branch took it in though its ship request was never approved.
    let agent_closed = started();
    closed(&agent_closed);
    // Its merge closed it, and is left to the agent to record from the forge.
    let pull_open = approved_to_ship();
    pr(&pull_open, "open", &[]);
    for mut yard in [agent_closed, pull_open] {
        merged_into_base(&mut yard);
        briefed(&yard, &[TAKES_NOTHING]);
        assert_eq!(assembly(&yard)["state"], "shipped");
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
    closed(&yard);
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
