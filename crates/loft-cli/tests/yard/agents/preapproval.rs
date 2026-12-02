//! The pre-approval of the specification's edits that a plan carries in its
//! `preapprovesSpecEdits` field, as `loft yard write` keeps it and `loft yard read` gives it.

use crate::common::yard::{Yard, block};

#[test]
fn a_plan_keeps_its_pre_approval_and_a_plan_without_the_field_pre_approves_nothing() {
    let yard = Yard::new();
    let batch = r#"[{"id": "build", "kind": "stage", "title": "Build"},
        {"id": "with", "kind": "plan", "stage": "build", "title": "P", "markdown": "x", "preapprovesSpecEdits": true},
        {"id": "without", "kind": "plan", "stage": "build", "title": "Q", "markdown": "y"}]"#;
    let written = yard.write("s1", batch, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let read = yard.read("s1", &[]);
    assert_eq!(
        block(&read, "with")["version"]["body"]["preapprovesSpecEdits"],
        true
    );
    assert!(
        block(&read, "without")["version"]["body"]
            .get("preapprovesSpecEdits")
            .is_none()
    );
}
