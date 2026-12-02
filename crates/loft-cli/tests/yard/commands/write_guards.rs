//! The guards of `loft yard write`: a stage made `active` or a plan sent while its writer is in
//! `spec`, and an approval sent in `spec` with no `spec-change` view at the tree's state root,
//! refused at `enforce` and written with a warning at `warn`.

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::Yard;
use crate::common::yard::claude::PRODUCT;
use crate::common::yard::events::{dir, log, post};

/// A repository holding the Reading List's `spec/`, with Yard Log open on a planned stage, its
/// page server serving it and session `s1`'s main agent in `spec`, with a change under `spec/`
/// that git sees.
fn in_spec() -> (Yard, Served) {
    let mut yard = Yard::with_spec();
    let stage = r#"[{"id": "next", "kind": "stage", "title": "Next", "status": "planned"},
        {"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;
    yard.write("s1", stage, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let edit = json!({"session": "s1", "dir": dir(&yard), "at": "2026-01-01T00:00:00Z",
        "kind": "tool.start", "tool": "Edit", "call": "e0", "spec": true});
    post(&served, &[edit]);
    yard.git = yard.git.clone().with("M ", PRODUCT);
    (yard, served)
}

fn refused_by(written: &Value) -> Option<&str> {
    (written["outcome"] == "refused" && written["errors"][0]["kind"] == "guard")
        .then(|| written["errors"][0]["message"].as_str())?
}

const ACTIVE: &str = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "done"},
    {"id": "next", "kind": "stage", "title": "Next", "status": "active"}]"#;
const PLAN: &str =
    r#"[{"id": "p1", "kind": "plan", "stage": "build", "title": "P", "markdown": "x"}]"#;
const APPROVAL: &str =
    r#"[{"id": "a1", "kind": "approval", "stage": "build", "title": "A", "markdown": "x"}]"#;

#[test]
fn a_stage_made_active_or_a_plan_sent_in_spec_is_refused_and_writes_nothing() {
    let (yard, _served) = in_spec();
    let before = yard.read("s1", &[])["revision"].clone();
    let active = yard.write("s1", ACTIVE, &[]);
    assert!(
        refused_by(&active).is_some_and(|reason| reason.contains("stage-or-plan-in-spec")),
        "{active}"
    );
    let plan = yard.write("s1", PLAN, &["--send"]);
    assert!(refused_by(&plan).is_some(), "{plan}");
    assert_eq!(yard.read("s1", &[])["revision"], before);
    let guards = log(&yard, "s1")
        .iter()
        .filter(|event| event["kind"] == "guard")
        .count();
    assert_eq!(guards, 2);
}

#[test]
fn other_blocks_are_written_in_spec() {
    let (yard, _served) = in_spec();
    let batch = r#"[{"id": "n1", "kind": "note", "stage": "build", "markdown": "x"},
        {"id": "q1", "kind": "question", "stage": "build", "header": "Pick", "prompt": "Which?", "options": [{"label": "A"}, {"label": "B"}]},
        {"id": "t1", "kind": "task", "stage": "build", "title": "T"},
        {"id": "d1", "kind": "decision", "stage": "build", "title": "D", "consequence": "C"},
        {"id": "a2", "kind": "approval", "stage": "build", "title": "A", "markdown": "x"},
        {"id": "p2", "kind": "plan", "stage": "build", "title": "P", "markdown": "x"},
        {"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#;
    let written = yard.write("s1", batch, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

#[test]
fn an_approval_sent_in_spec_needs_a_view_at_the_state_root_in_yard_log_or_in_its_own_batch() {
    let (yard, _served) = in_spec();
    let alone = yard.write("s1", APPROVAL, &["--send"]);
    assert!(
        refused_by(&alone)
            .is_some_and(|reason| reason.contains("approval-without-spec-change-view")),
        "{alone}"
    );
    let with_view = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "A", "markdown": "x"}]"#;
    let written = yard.write("s1", with_view, &["--send"]);
    assert_eq!(written["outcome"], "written", "{written}");
}

#[test]
fn a_view_in_the_same_write_lets_no_approval_through_where_the_tree_has_no_state_root() {
    let (yard, _served) = in_spec();
    let feature = yard
        .scratch
        .0
        .join("spec/products/reading-list/sharing/share-a-list.yaml");
    let mut text = std::fs::read_to_string(&feature).unwrap();
    text.push_str("mentions:\n  - 01a00000-0000-7000-8000-000000000000\n");
    std::fs::write(&feature, text).unwrap();
    let with_view = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "A", "markdown": "x"}]"#;
    let written = yard.write("s1", with_view, &["--send"]);
    assert!(
        refused_by(&written)
            .is_some_and(|reason| reason.contains("approval-without-spec-change-view")),
        "{written}"
    );
}

#[test]
fn an_approval_sent_while_the_latest_view_was_recorded_at_another_state_root_is_refused() {
    let (yard, _served) = in_spec();
    yard.write(
        "s1",
        r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#,
        &[],
    );
    yard.scratch.edit(
        "products/reading-list/sharing/share-a-list.yaml",
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
    let stale = yard.write("s1", APPROVAL, &["--send"]);
    assert!(refused_by(&stale).is_some(), "{stale}");
}

#[test]
fn an_approval_sent_in_build_needs_no_view() {
    let yard = Yard::with_spec();
    yard.write(
        "s1",
        r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#,
        &[],
    );
    let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let written = yard.write("s1", APPROVAL, &["--send"]);
    assert_eq!(written["outcome"], "written", "{written}");
}

#[test]
fn at_warn_a_refused_write_is_written_with_its_warning() {
    let (mut yard, _served) = in_spec();
    yard.git = yard.git.clone().with_config("loft.guards", "warn");
    let written = yard.write("s1", ACTIVE, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let warning = written["warnings"][0].as_str().unwrap();
    assert!(warning.contains("stage-or-plan-in-spec"), "{warning}");
}

#[test]
fn at_warn_a_write_refused_for_another_reason_keeps_no_warning() {
    let (mut yard, _served) = in_spec();
    yard.git = yard.git.clone().with_config("loft.guards", "warn");
    let guards = |yard: &Yard| {
        log(yard, "s1")
            .iter()
            .filter(|event| event["kind"] == "guard")
            .count()
    };
    let stale = yard.write("s1", ACTIVE, &["--based-on", "0"]);
    assert_eq!(stale["outcome"], "refused", "{stale}");
    assert_eq!(guards(&yard), 0, "nothing was written");
    let written = yard.write("s1", ACTIVE, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_eq!(guards(&yard), 1);
}

#[test]
fn at_warn_the_text_output_of_a_write_names_each_warning_as_its_json_does() {
    let (mut yard, _served) = in_spec();
    yard.git = yard.git.clone().with_config("loft.guards", "warn");
    let input = yard.scratch.home().join("text-input.json");
    std::fs::write(&input, ACTIVE).unwrap();
    let output = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .args(["yard", "write", "--session", "s1", "--input"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    let warnings: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("warning: "))
        .collect();
    assert_eq!(warnings.len(), 1, "{text}");
    assert!(warnings[0].contains("stage-or-plan-in-spec"), "{text}");
    assert!(warnings[0].contains("Next:"), "{text}");
}
