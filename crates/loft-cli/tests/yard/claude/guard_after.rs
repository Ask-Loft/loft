//! The guards in the Claude Yard hook after a shell call whose commits they could not read
//! whole before it ran: a script that commits, an amend, a second commit, one whose files the
//! call stages and pathspecs read from a file. Each commit git's reflog records as made since the
//! call started that holds `spec/` and other files, or `spec/` before its gate, is recorded with
//! its commit, at every level, and a checkout, a merge or a reset records nothing, through the
//! shipped binary with simulated git and a running page server.

use serde_json::{Value, json};
use software_plant::GitScenario;

use crate::common::yard::Yard;
use crate::yard::claude::guards::{PRODUCT, approved, guards, running, served, viewed};
use crate::yard::claude::hook::hook;
use crate::yard::serve::events::log;
use crate::yard::serve::page_data::log_of;

const BOTH: [&str; 2] = [PRODUCT, "src/lib.rs"];

/// Runs `command` as call `call` of session `s1`'s main agent: its `PreToolUse`, then `git`
/// moved by the call, then the hook `end` that ends it; gives the `PreToolUse`'s output.
fn ran(
    yard: &mut Yard,
    (call, command): (&str, &str),
    git: impl FnOnce(GitScenario) -> GitScenario,
    end: &str,
) -> Value {
    let mut start = running(yard, command);
    start["tool_use_id"] = json!(call);
    let output = hook(yard, &start, None)["hookOutput"].clone();
    yard.git = git(yard.git.clone());
    let mut ended = start;
    ended["hook_event_name"] = json!(end);
    hook(yard, &ended, None);
    output
}

fn recorded(times: usize) -> Vec<(String, String)> {
    vec![
        (
            "spec-and-code-in-one-commit".to_owned(),
            "recorded".to_owned()
        );
        times
    ]
}

#[test]
fn a_commit_a_script_makes_that_holds_spec_and_code_is_recorded_once_made() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &["README.md"]);
    let script = ("t1", "sh scripts/save.sh");
    let output = ran(
        &mut yard,
        script,
        |git| git.committed("c1", &BOTH),
        "PostToolUse",
    );
    assert_eq!(output, json!({}), "nothing is read before the call");
    assert_eq!(guards(&yard), recorded(1));
}

#[test]
fn a_call_that_commits_nothing_new_or_only_spec_past_its_gate_or_only_code_records_nothing() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &BOTH);
    viewed(&yard, "build", "v1");
    approved(&yard, "build", "a1");
    ran(&mut yard, ("t1", "ls"), |git| git, "PostToolUse");
    let script = ("t2", "sh scripts/save.sh");
    ran(
        &mut yard,
        script,
        |git| git.committed("c1", &[PRODUCT]),
        "PostToolUse",
    );
    let code = ["src/lib.rs", "loft.trace.yaml"];
    let script = ("t3", "sh scripts/save.sh");
    ran(
        &mut yard,
        script,
        |git| git.committed("c2", &code),
        "PostToolUse",
    );
    assert_eq!(guards(&yard), Vec::new());
}

#[test]
fn a_checkout_a_merge_or_a_reset_onto_a_mixed_commit_records_nothing() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let moves = [
        (
            "t1",
            "git checkout develop",
            "checkout: moving from feature to develop",
        ),
        ("t2", "git merge develop", "merge develop: Fast-forward"),
        ("t3", "git reset --hard c9", "reset: moving to c9"),
    ];
    for (call, command, subject) in moves {
        let commit = format!("{call}-head");
        let to = |git: GitScenario| git.moved(&commit, subject, &BOTH);
        ran(&mut yard, (call, command), to, "PostToolUse");
    }
    assert_eq!(guards(&yard), Vec::new());
}

#[test]
fn each_commit_a_call_makes_is_read_and_a_failed_call_is_read_too() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let script = ("t1", "sh scripts/save-twice.sh");
    let twice = |git: GitScenario| git.committed("c1", &BOTH).committed("c2", &BOTH);
    ran(&mut yard, script, twice, "PostToolUse");
    assert_eq!(guards(&yard), recorded(2), "each mixed commit of the call");
    let failing = ("t2", "sh scripts/save-then-fail.sh");
    ran(
        &mut yard,
        failing,
        |git| git.committed("c3", &BOTH),
        "PostToolUseFailure",
    );
    assert_eq!(
        guards(&yard),
        recorded(3),
        "a call that fails after it commits"
    );
}

#[test]
fn an_amend_and_pathspecs_from_a_file_are_recorded_after_they_run_at_enforce_too() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", PRODUCT)
        .with("M ", "src/lib.rs")
        .committed("c0", &[PRODUCT]);
    let amend = |git: GitScenario| git.moved("c1", "commit (amend): x", &BOTH);
    let output = ran(
        &mut yard,
        ("t1", "git commit --amend --no-edit"),
        amend,
        "PostToolUse",
    );
    assert_eq!(
        output,
        json!({}),
        "an amend is not read before it runs, whatever the index holds"
    );
    let from_file = ("t2", "git commit --pathspec-from-file=paths.txt -m x");
    ran(
        &mut yard,
        from_file,
        |git| git.committed("c2", &BOTH),
        "PostToolUse",
    );
    assert_eq!(guards(&yard), recorded(2));
}

#[test]
fn a_second_commit_of_a_call_after_one_the_guard_read_is_recorded() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let chained = ("t1", "git commit -m x && git commit -am y");
    let both = |git: GitScenario| git.committed("c1", &[PRODUCT]).committed("c2", &BOTH);
    ran(&mut yard, chained, both, "PostToolUse");
    let before_gate = ("spec-commit-before-gate".to_owned(), "recorded".to_owned());
    assert_eq!(
        guards(&yard),
        [vec![before_gate], recorded(1)].concat(),
        "the first commit read before the call held nothing; once made, it holds `spec/`"
    );
}

#[test]
fn a_breach_told_before_a_call_is_not_recorded_again_after_it() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with_config("loft.guards", "warn")
        .with("M ", PRODUCT)
        .with("M ", "src/lib.rs")
        .committed("c0", &[PRODUCT]);
    let commit = ("t1", "git commit -m x");
    ran(
        &mut yard,
        commit,
        |git| git.committed("c1", &BOTH),
        "PostToolUse",
    );
    assert_eq!(
        guards(&yard),
        [("spec-and-code-in-one-commit".to_owned(), "told".to_owned())]
    );
}

#[test]
fn on_an_orphan_branch_only_the_commits_of_the_call_are_read() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &BOTH).orphan();
    let first = |git: GitScenario| git.moved("c1", "commit (initial): docs", &["README.md"]);
    ran(
        &mut yard,
        ("t1", "git commit -m docs"),
        first,
        "PostToolUse",
    );
    assert_eq!(
        guards(&yard),
        Vec::new(),
        "the other branch's mixed commit is not the call's"
    );
}

#[test]
fn a_call_that_starts_on_a_branch_with_no_commit_takes_no_older_commit_as_its_own() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .moved("c0", "commit (initial): first", &["README.md"])
        .committed("c1", &BOTH)
        .orphan();
    ran(&mut yard, ("t1", "ls"), |git| git, "PostToolUse");
    assert_eq!(guards(&yard), Vec::new(), "the branch still has no commit");
    let switched = |git: GitScenario| git.moved("c9", "checkout: moving from x to develop", &[]);
    ran(
        &mut yard,
        ("t2", "git switch develop"),
        switched,
        "PostToolUse",
    );
    assert_eq!(
        guards(&yard),
        Vec::new(),
        "a checkout makes no commit, and what came before it is not the call's"
    );
}

#[test]
fn a_session_keeps_the_commit_of_at_most_64_shell_calls_and_drops_the_oldest() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let heads = yard.scratch.home().join(".yard/claude/heads/s1");
    std::fs::create_dir_all(&heads).unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for kept in 0..64u64 {
        let file = std::fs::File::create(heads.join(format!("old-{kept:02}"))).unwrap();
        file.set_modified(past + std::time::Duration::from_secs(kept))
            .unwrap();
    }
    let mut start = running(&yard, "sh scripts/save.sh");
    start["tool_use_id"] = json!("t-new");
    hook(&yard, &start, None);
    let mut names: Vec<String> = std::fs::read_dir(&heads)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 64, "{names:?}");
    assert!(names.contains(&"t-new".to_owned()), "{names:?}");
    assert!(!names.contains(&"old-00".to_owned()), "{names:?}");
}

#[test]
fn a_commit_that_concludes_a_merge_a_cherry_pick_or_a_revert_is_neither_denied_nor_kept() {
    let concluded = [
        ("merge", "commit (merge): Merge branch 'develop'"),
        ("cherry-pick", "commit (cherry-pick): pick"),
        ("revert", "commit: Revert \"pick\""),
    ];
    for (at, (operation, subject)) in concluded.into_iter().enumerate() {
        let (mut yard, _served) = served();
        let stopped = yard
            .git
            .clone()
            .committed("c0", &[PRODUCT])
            .with("M ", PRODUCT)
            .with("M ", "src/lib.rs");
        yard.git = match operation {
            "merge" => stopped.merging("other"),
            "cherry-pick" => stopped.picking("other"),
            _ => stopped.reverting("other"),
        };
        let call = format!("t{at}");
        let made = |git: GitScenario| git.moved("c1", subject, &BOTH);
        let output = ran(
            &mut yard,
            (&call, "git commit --no-edit"),
            made,
            "PostToolUse",
        );
        assert_eq!(output, json!({}), "{operation}");
        assert_eq!(guards(&yard), Vec::new(), "{operation}");
    }
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let merged = |git: GitScenario| git.moved("c1", "commit (merge): Merge branch 'x'", &BOTH);
    ran(
        &mut yard,
        ("t9", "sh scripts/merge.sh"),
        merged,
        "PostToolUse",
    );
    assert_eq!(
        guards(&yard),
        Vec::new(),
        "a merge's commit carries another branch's work"
    );
}

#[test]
fn a_call_told_of_a_breach_before_it_ran_still_has_its_later_commits_read() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with_config("loft.guards", "warn")
        .with("M ", PRODUCT)
        .committed("c0", &[PRODUCT]);
    let chained = ("t1", "git commit -m spec && git commit -am code");
    let both = |git: GitScenario| git.committed("c1", &[PRODUCT]).committed("c2", &BOTH);
    ran(&mut yard, chained, both, "PostToolUse");
    let told = ("spec-commit-before-gate".to_owned(), "told".to_owned());
    assert_eq!(guards(&yard), [vec![told], recorded(1)].concat());
}

#[test]
fn a_commit_of_spec_staged_in_the_same_call_is_judged_against_the_gate_once_made() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &BOTH);
    let staged = ("t1", "git add spec/ && git commit -m spec");
    let output = ran(
        &mut yard,
        staged,
        |git| git.committed("c1", &[PRODUCT]),
        "PostToolUse",
    );
    assert_eq!(output, json!({}), "the index held nothing before the call");
    let before_gate = ("spec-commit-before-gate".to_owned(), "recorded".to_owned());
    assert_eq!(guards(&yard), std::slice::from_ref(&before_gate));
    viewed(&yard, "build", "v1");
    approved(&yard, "build", "a1");
    let again = ("t2", "git add spec/ && git commit -m spec");
    ran(
        &mut yard,
        again,
        |git| git.committed("c2", &[PRODUCT]),
        "PostToolUse",
    );
    assert_eq!(
        guards(&yard),
        [before_gate],
        "once the gate lets `spec/` through, its commit is kept as nothing"
    );
}

#[test]
fn a_breach_kept_once_its_commit_is_made_names_the_commit_each_call_found() {
    let (mut yard, served) = served();
    yard.git = yard.git.clone().committed("c0", &[PRODUCT]);
    let start = |yard: &Yard, call: &str| {
        let mut start = running(yard, "sh scripts/save.sh");
        start["tool_use_id"] = json!(call);
        hook(yard, &start, None);
        start
    };
    let first = start(&yard, "t1");
    let second = start(&yard, "t2");
    yard.git = yard.git.clone().committed("c1", &BOTH);
    for mut call in [first, second] {
        call["hook_event_name"] = json!("PostToolUse");
        hook(&yard, &call, None);
    }
    let commits: Vec<Value> = log(&yard, "s1")
        .iter()
        .filter(|event| event["kind"] == "guard")
        .map(|event| event["commit"].clone())
        .collect();
    assert_eq!(
        commits,
        [json!("c1"), json!("c1")],
        "both calls running at once find the commit; the page marks it once"
    );
    let read = log_of(&yard, &served, "feature");
    let kept = read["activity"][0]["guards"].as_array().cloned();
    let named: Vec<Value> = kept
        .unwrap_or_default()
        .iter()
        .map(|guard| guard["commit"].clone())
        .collect();
    assert_eq!(named, [json!("c1"), json!("c1")], "{read}");
}
