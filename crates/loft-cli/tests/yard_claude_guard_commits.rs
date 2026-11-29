//! The guards in the Claude Yard hook before a `git commit`: what a commit holds, as its
//! staged files, `--all`, its pathspecs and its renames give it, and the spec gate a commit of
//! `spec/` waits on, through the shipped binary with simulated git and a running page server.

use serde_json::json;

use crate::yard::Yard;
use crate::yard_claude_guards::{PRODUCT, denied, running, served};
use crate::yard_claude_hook::hook;

#[test]
fn a_commit_of_spec_and_other_files_is_denied_naming_the_spec_files_to_commit_alone() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml")
        .with("M ", "src/lib.rs");
    let reason = denied(&hook(
        &yard,
        &running(&yard, "git add -A && git commit -m x"),
        None,
    ))
    .expect("the commit is denied")
    .to_owned();
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
    assert!(
        reason.contains("spec/products/reading-list/product.yaml alone"),
        "{reason}"
    );
}

#[test]
fn a_commit_with_all_counts_the_tracked_changes_it_would_stage() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml")
        .with(" M", "src/lib.rs");
    assert!(
        denied(&hook(&yard, &running(&yard, "git commit -m x"), None))
            .is_none_or(|reason| !reason.contains("one-commit"))
    );
    let all = hook(&yard, &running(&yard, "git commit -am x"), None);
    assert!(
        denied(&all).is_some_and(|reason| reason.contains("spec-and-code-in-one-commit")),
        "{all}"
    );
}

#[test]
fn a_commit_given_pathspecs_counts_the_changes_they_name_and_with_include_the_staged_files() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with(" M", PRODUCT)
        .with(" M", "src/lib.rs");
    let both = format!("git commit -m x {PRODUCT} src/lib.rs");
    let reason = denied(&hook(&yard, &running(&yard, &both), None)).map(ToOwned::to_owned);
    assert!(
        reason
            .as_deref()
            .is_some_and(|reason| reason.contains("spec-and-code-in-one-commit")),
        "{reason:?}"
    );
    yard.git = yard.git.clone().with("M ", "src/main.rs");
    let code = running(&yard, "git commit -m x src/lib.rs");
    assert!(
        denied(&hook(&yard, &code, None)).is_none_or(|reason| !reason.contains("one-commit")),
        "the pathspecs leave the spec change out"
    );
    let spec = format!("git commit -m x {PRODUCT}");
    let included = running(&yard, &format!("git commit --include -m x {PRODUCT}"));
    assert!(
        denied(&hook(&yard, &running(&yard, &spec), None))
            .is_none_or(|reason| !reason.contains("one-commit"))
    );
    assert!(
        denied(&hook(&yard, &included, None))
            .is_some_and(|reason| reason.contains("spec-and-code-in-one-commit")),
        "the staged file comes along with the spec change"
    );
}

#[test]
fn a_commit_of_a_file_renamed_out_of_spec_counts_as_a_change_under_spec() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().renamed(PRODUCT, "src/product.yaml");
    let reason = denied(&hook(&yard, &running(&yard, "git commit -m x"), None))
        .expect("the rename holds spec and code")
        .to_owned();
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
}

#[test]
fn a_commit_of_spec_alone_is_denied_until_a_view_at_the_state_root_is_approved() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let commit = running(&yard, "git commit -m spec");
    let before = denied(&hook(&yard, &commit, None)).map(ToOwned::to_owned);
    assert!(
        before
            .as_deref()
            .is_some_and(|reason| reason.contains("spec-commit-before-gate")),
        "{before:?}"
    );
    let gate = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "x"}]"#;
    yard.write("s1", gate, &["--send"]);
    assert!(
        denied(&hook(&yard, &commit, None)).is_some(),
        "an open approval lets no commit through"
    );
    yard.answer("s1", r#"[{"block": "a1", "verdict": "approved"}]"#);
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

/// Sends approval `id` in stage `stage`, which the person approves.
fn approved(yard: &Yard, stage: &str, id: &str) {
    let approval = json!([{"id": id, "kind": "approval", "stage": stage, "title": "Spec",
        "markdown": id}]);
    yard.write("s1", &approval.to_string(), &["--send"]);
    yard.answer(
        "s1",
        &json!([{"block": id, "verdict": "approved"}]).to_string(),
    );
}

/// Records the `spec-change` view `id` in stage `stage`.
fn viewed(yard: &Yard, stage: &str, id: &str) {
    let view = json!([{"id": id, "kind": "loft", "stage": stage, "view": "spec-change"}]);
    yard.write("s1", &view.to_string(), &[]);
}

#[test]
fn an_approval_counts_for_the_view_only_in_its_stage_placed_after_it_and_sent_since() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let review = r#"[{"id": "review", "kind": "stage", "title": "Review", "status": "planned"}]"#;
    yard.write("s1", review, &[]);
    let commit = running(&yard, "git commit -m spec");
    let early = r#"[{"id": "a0", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "a0"}]"#;
    yard.write("s1", early, &[]);
    viewed(&yard, "build", "v1");
    approved(&yard, "review", "a1");
    let other_stage = denied(&hook(&yard, &commit, None))
        .expect("an approval in another stage does not count")
        .to_owned();
    assert!(
        other_stage.contains("spec-commit-before-gate"),
        "{other_stage}"
    );
    approved(&yard, "build", "a0");
    let placed_before = denied(&hook(&yard, &commit, None))
        .expect("an approval placed before the view does not count, sent after it or not")
        .to_owned();
    assert!(
        placed_before.contains("Next: 1. Send an approval after the view"),
        "{placed_before}"
    );
    approved(&yard, "build", "a2");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
    let path = yard.scratch.0.join(PRODUCT);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replacen("name: \"", "name: \"The ", 1)).unwrap();
    viewed(&yard, "build", "v2");
    let reason = denied(&hook(&yard, &commit, None))
        .expect("the approval was sent before the view recorded last")
        .to_owned();
    assert!(
        reason.contains("Next: 1. Send an approval after the view"),
        "{reason}"
    );
    approved(&yard, "build", "a3");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
    std::fs::write(&path, text.replacen("name: \"", "name: \"A ", 1)).unwrap();
    viewed(&yard, "build", "v3");
    let between = r#"[{"id": "n1", "kind": "note", "stage": "build", "markdown": "between"}]"#;
    yard.write("s1", between, &[]);
    approved(&yard, "build", "a4");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "an approval placed after another block that follows the view does not count"
    );
}

#[test]
fn only_the_approval_placed_directly_after_the_view_counts_for_it() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let commit = running(&yard, "git commit -m spec");
    viewed(&yard, "build", "v1");
    let note = r#"[{"id": "n1", "kind": "note", "stage": "build", "markdown": "n1"}]"#;
    yard.write("s1", note, &[]);
    approved(&yard, "build", "a1");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some(),
        "a note lies between the view and the approval"
    );
    let placed = json!([{"id": "a2", "kind": "approval", "stage": "build", "title": "Spec",
        "markdown": "a2", "after": "v1"}]);
    yard.write("s1", &placed.to_string(), &["--send"]);
    yard.answer("s1", r#"[{"block": "a2", "verdict": "approved"}]"#);
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn a_withdrawn_approval_written_again_and_approved_counts_for_the_view() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let gate = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "x"}]"#;
    let sent = yard.write("s1", gate, &["--send"]);
    let submission = sent["submission"].as_str().unwrap();
    yard.run(&["withdraw", "--session", "s1", "--submission", submission]);
    let again =
        r#"[{"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "y"}]"#;
    yard.write("s1", again, &["--send"]);
    yard.answer("s1", r#"[{"block": "a1", "verdict": "approved"}]"#);
    let commit = running(&yard, "git commit -m spec");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn an_approved_plan_that_pre_approves_spec_edits_takes_the_place_of_the_approval() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let plan = r#"[{"id": "p1", "kind": "plan", "stage": "build", "title": "P", "markdown": "x", "preapprovesSpecEdits": true},
        {"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#;
    yard.write("s1", plan, &["--send"]);
    let commit = running(&yard, "git commit -m spec");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some(),
        "a plan not yet approved pre-approves nothing"
    );
    yard.answer("s1", r#"[{"block": "p1", "verdict": "approved"}]"#);
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

/// A plan `id` that pre-approves the specification's edits where `preapproves` says so, sent
/// and then decided by the person with `verdict`.
fn decided_plan(yard: &Yard, id: &str, preapproves: bool, verdict: &str) {
    let plan = json!([{"id": id, "kind": "plan", "stage": "build", "title": id, "markdown": "x",
        "preapprovesSpecEdits": preapproves}]);
    yard.write("s1", &plan.to_string(), &["--send"]);
    let answer = json!([{"block": id, "verdict": verdict}]);
    yard.answer("s1", &answer.to_string());
}

#[test]
fn a_rejected_plan_pre_approves_nothing_and_a_later_approved_plan_without_it_ends_the_pre_approval()
{
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let view = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#;
    yard.write("s1", view, &[]);
    let commit = running(&yard, "git commit -m spec");
    decided_plan(&yard, "p1", true, "rejected");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "a rejected plan pre-approves nothing"
    );
    decided_plan(&yard, "p2", true, "approved");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
    decided_plan(&yard, "p3", false, "approved");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "a later approved plan without the field ends the pre-approval"
    );
}

#[test]
fn a_commit_of_spec_that_would_not_hold_the_working_trees_spec_is_denied_naming_the_paths() {
    let (mut yard, _served) = served();
    let untracked = "spec/products/reading-list/more.yaml";
    yard.git = yard.git.clone().with("MM", PRODUCT);
    let reason = denied(&hook(&yard, &running(&yard, "git commit -m spec"), None))
        .expect("the commit leaves the unstaged change behind")
        .to_owned();
    assert!(reason.contains("spec-commit-differs-from-tree"), "{reason}");
    assert!(reason.contains("git add spec/"), "{reason}");
    assert!(reason.contains(PRODUCT), "{reason}");
    let all = hook(&yard, &running(&yard, "git commit -am spec"), None);
    assert!(
        denied(&all).is_some_and(|reason| !reason.contains("differs-from-tree")),
        "--all holds the change, and the gate is what is left"
    );
    yard.git = yard.git.clone().with("??", untracked);
    let reason = denied(&hook(&yard, &running(&yard, "git commit -am spec"), None))
        .expect("the commit leaves the untracked file behind")
        .to_owned();
    assert!(reason.contains("spec-commit-differs-from-tree"), "{reason}");
    assert!(reason.contains(untracked), "{reason}");
}

#[test]
fn a_plan_whose_pre_approval_is_turned_on_after_its_decision_pre_approves_nothing_until_decided_again()
 {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    viewed(&yard, "build", "v1");
    let commit = running(&yard, "git commit -m spec");
    decided_plan(&yard, "p1", false, "approved");
    let turned_on = json!([{"id": "p1", "kind": "plan", "stage": "build", "title": "p1",
        "markdown": "x", "preapprovesSpecEdits": true}]);
    yard.write("s1", &turned_on.to_string(), &[]);
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "the person decided the plan before it pre-approved anything"
    );
    decided_plan(&yard, "p1", true, "approved");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn a_later_plan_rewritten_or_sent_again_does_not_revive_an_earlier_pre_approval() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    viewed(&yard, "build", "v1");
    let commit = running(&yard, "git commit -m spec");
    decided_plan(&yard, "p1", true, "approved");
    decided_plan(&yard, "p2", false, "approved");
    let rewritten = json!([{"id": "p2", "kind": "plan", "stage": "build", "title": "p2",
        "markdown": "rewritten", "preapprovesSpecEdits": false}]);
    yard.write("s1", &rewritten.to_string(), &[]);
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "rewriting the later plan leaves the earlier one's pre-approval ended"
    );
    let sent = yard.write("s1", &rewritten.to_string(), &["--send"]);
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "sending the later plan again leaves the earlier one's pre-approval ended"
    );
    let submission = sent["submission"].as_str().unwrap();
    yard.run(&["withdraw", "--session", "s1", "--submission", submission]);
    decided_plan(&yard, "p1", true, "approved");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn a_commit_of_spec_while_git_ignores_a_file_under_it_is_denied_naming_the_file() {
    let (mut yard, _served) = served();
    let ignored = "spec/products/reading-list/old.bak";
    yard.git = yard
        .git
        .clone()
        .with("M ", PRODUCT)
        .with_ignored_file(ignored);
    let gate = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "x"}]"#;
    yard.write("s1", gate, &["--send"]);
    yard.answer("s1", r#"[{"block": "a1", "verdict": "approved"}]"#);
    let reason = denied(&hook(&yard, &running(&yard, "git commit -m spec"), None))
        .expect("the commit would not hold the ignored file the reader reads")
        .to_owned();
    assert!(reason.contains("spec-commit-differs-from-tree"), "{reason}");
    assert!(reason.contains(ignored), "{reason}");
    assert!(reason.contains("git ignores"), "{reason}");
}
