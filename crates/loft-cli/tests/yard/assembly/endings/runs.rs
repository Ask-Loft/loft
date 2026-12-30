//! What the record of a declared check's run gives on a merged Assembly, whether an agent's command
//! or its adapter's hooks make it: the merge is recorded first, dated as it would be without the
//! run, and the shipped Assembly takes neither the start of a run nor its end.

use serde_json::{Value, json};
use software_plant::Clock;

use super::{approved_to_ship, at_qa, last_cycle, on_its_base, paths, pr, read_at, says_shipped};
use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::hook;
use crate::common::yard::{EPOCH_TEXT, Yard, block};
use crate::yard::assembly::STARTED;
use crate::yard::assembly::checks::{ran, shell_call};

/// The check QA declares.
const CHECK: &str = "cargo nextest run";

/// An Assembly at QA whose stage `qa`, active for session `s1`, declares [`CHECK`].
fn declaring() -> Yard {
    let yard = at_qa();
    write_stages(&yard, &[]);
    yard
}

/// Makes the stage `qa` of `yard` active for session `s1`, declaring [`CHECK`], once `before` it.
fn write_stages(yard: &Yard, before: &[Value]) {
    let stage = json!({"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                       "checks": [CHECK]});
    let batch = json!([before, &[stage]].concat());
    let written = yard.write("s1", &batch.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// Makes the base branch of the Assembly in `yard` take over the branch's own commits, as a
/// fast-forward does, and the clock stand 2,400 seconds after the last change to its Yard Log.
fn fast_forwarded(yard: &mut Yard) {
    super::fast_forwarded(yard, ("0d0d0d0", EPOCH - 100), STARTED);
    yard.clock = Clock::fixed(EPOCH + 2_400);
}

/// The runs of the stage `qa` in `read`.
fn runs(read: &Value) -> Vec<Value> {
    let runs = &block(read, "qa")["runs"];
    runs.as_array().cloned().unwrap_or_default()
}

/// Asserts that `read` gives the merge of [`fast_forwarded`], dated by the last change before it,
/// with none of the time since at work.
fn merged_at_the_last_change(read: &Value) {
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["mergedAt"], EPOCH_TEXT, "{merged}");
    assert_eq!(last_cycle(read)["atWork"], 0, "{read}");
}

#[test]
fn the_start_of_a_run_that_meets_the_merge_first_records_the_merge_and_no_run() {
    let mut yard = declaring();
    fast_forwarded(&mut yard);
    let started = ran(&yard, &["--command", CHECK]);
    assert_eq!(started["outcome"], "unmatched", "{started}");
    let read = read_at(&mut yard, 3_000);
    let act = &read["yardLog"]["assembly"]["merged"]["act"];
    assert_eq!(act["at"], "2026-01-01T00:40:00Z", "the run recorded it");
    merged_at_the_last_change(&read);
    assert_eq!(runs(&read), Vec::<Value>::new());
}

#[test]
fn the_end_of_a_run_that_meets_the_merge_first_records_the_merge_and_is_refused_as_shipped() {
    let mut yard = declaring();
    let started = ran(&yard, &["--command", CHECK]);
    let key = started["runs"][0]["key"].as_str().unwrap().to_owned();
    fast_forwarded(&mut yard);
    for given in ["first", "again"] {
        says_shipped(&ran(&yard, &["--end", &key, "--exit", "0"]));
        let read = read_at(&mut yard, 2_500);
        let act = &read["yardLog"]["assembly"]["merged"]["act"];
        assert_eq!(act["at"], "2026-01-01T00:40:00Z", "given {given}: {act}");
        merged_at_the_last_change(&read);
        assert_eq!(runs(&read)[0]["exit"], Value::Null);
    }
}

#[test]
fn a_run_on_an_assembly_whose_agent_is_to_record_its_merge_changes_nothing_once_it_is_merged() {
    let mut yard = approved_to_ship();
    let ship = json!({"id": "ship", "kind": "stage", "title": "ship", "status": "planned"});
    write_stages(&yard, &[ship]);
    let started = ran(&yard, &["--command", CHECK]);
    let key = started["runs"][0]["key"].as_str().unwrap().to_owned();
    pr(&yard, "open", &[]);
    fast_forwarded(&mut yard);
    let before = snapshot(&yard.scratch.0.join(".yard"));
    assert_eq!(ran(&yard, &["--command", CHECK])["outcome"], "unmatched");
    says_shipped(&ran(&yard, &["--end", &key, "--exit", "0"]));
    hook(&yard, &shell_call(&yard, "PreToolUse", "c1", CHECK), None);
    assert!(
        snapshot(&yard.scratch.0.join(".yard")) == before,
        "a file changed"
    );
}

#[test]
fn an_adapter_s_hooks_that_meet_the_merge_first_record_the_merge_and_neither_end_of_a_run() {
    for (event, count) in [("PreToolUse", 0), ("PostToolUse", 1)] {
        let mut yard = declaring();
        if event == "PostToolUse" {
            hook(&yard, &shell_call(&yard, "PreToolUse", "c1", CHECK), None);
        }
        fast_forwarded(&mut yard);
        hook(&yard, &shell_call(&yard, event, "c1", CHECK), None);
        let read = read_at(&mut yard, 3_000);
        let act = &read["yardLog"]["assembly"]["merged"]["act"];
        assert_eq!(act["at"], "2026-01-01T00:40:00Z", "{event}: {act}");
        assert_eq!(act["by"]["session"], "s1", "{event}: {act}");
        merged_at_the_last_change(&read);
        let runs = runs(&read);
        assert_eq!(runs.len(), count, "{event}: {runs:?}");
        assert!(runs.iter().all(|run| run["exit"].is_null()), "{runs:?}");
    }
}

#[test]
fn a_run_that_ends_once_its_worktree_is_on_the_base_branch_leaves_the_merge_to_its_own() {
    let mut yard = declaring();
    hook(&yard, &shell_call(&yard, "PreToolUse", "c1", CHECK), None);
    let (own, clock) = (yard.git.clone(), yard.clock.clone());
    let at = paths(&yard);
    yard.clock = Clock::fixed(EPOCH + 2_400);
    on_its_base(&mut yard, &at, "0d0d0d0", EPOCH - 100);
    let before = snapshot(&yard.folder(&at.branch));
    hook(&yard, &shell_call(&yard, "PostToolUse", "c1", CHECK), None);
    assert!(
        snapshot(&yard.folder(&at.branch)) == before,
        "a file changed"
    );
    (yard.git, yard.clock) = (own, clock);
    fast_forwarded(&mut yard);
    merged_at_the_last_change(&read_at(&mut yard, 3_000));
}
