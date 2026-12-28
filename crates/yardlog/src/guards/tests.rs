use std::path::Path;

use super::{Action, Approval, Facts, File, Gate, Place, Plans, Rule, judge};
use crate::modes::Mode;
use crate::strictness::{Level, Response};

fn files(paths: &[&str]) -> Vec<File> {
    paths.iter().map(|path| File::relative(path)).collect()
}

/// A commit of `paths` that leaves nothing of `spec/` behind.
fn commit(paths: &[&str]) -> Action {
    Action::Commit {
        files: files(paths),
        left_behind: Vec::new(),
        ignored: Vec::new(),
    }
}

fn outside() -> File {
    File::at(Path::new("/work/tree"), Path::new("/elsewhere/notes.txt"))
}

/// A specification that has passed its gate.
const PASSED: Gate = Gate {
    checks_pass: Some(true),
    view_at_root: true,
    approval: Approval::Approved,
    preapproved: false,
    pinned_at_root: false,
};

/// The facts of `gate`, with no plan approved, waiting or warned of.
fn at(gate: Gate) -> Facts<'static> {
    Facts {
        gate,
        ..Facts::default()
    }
}

/// The facts of `plans`, with nothing of the gate passed.
fn planned(plans: Plans) -> Facts<'static> {
    Facts {
        plans,
        ..Facts::default()
    }
}

fn rule(mode: Mode, action: &Action, facts: Facts) -> Option<Rule> {
    judge(mode, action, facts).map(|breach| breach.rule)
}

fn edit(paths: &[&str]) -> Action {
    Action::Edit(files(paths))
}

#[test]
fn files_are_placed_under_spec_elsewhere_neither_or_outside_the_tree() {
    let root = Path::new("/work/tree");
    let place = |path: &str| File::at(root, Path::new(path)).place();
    assert_eq!(place("/work/tree/spec/products/a.yaml"), Place::Spec);
    assert_eq!(place("/work/tree/src/lib.rs"), Place::Elsewhere);
    assert_eq!(place("/work/tree/loft.trace.yaml"), Place::Neither);
    assert_eq!(place("/work/tree/.yard/feat/x/stage.yaml"), Place::Neither);
    assert_eq!(place("/elsewhere/notes.txt"), Place::Outside);
    assert_eq!(place("/work/tree/../other/x.rs"), Place::Outside);
}

#[test]
fn an_edit_outside_spec_is_refused_in_spec_and_an_edit_under_spec_trace_or_outside_is_let_through()
{
    let facts = Facts::default();
    assert_eq!(
        rule(Mode::Spec, &edit(&["src/lib.rs"]), facts),
        Some(Rule::CodeInSpec)
    );
    assert_eq!(
        rule(Mode::Spec, &edit(&["spec/products/a.yaml"]), facts),
        None
    );
    assert_eq!(rule(Mode::Spec, &edit(&["loft.trace.yaml"]), facts), None);
    assert_eq!(
        rule(Mode::Spec, &Action::Edit(vec![outside()]), facts),
        None
    );
}

#[test]
fn a_refusal_in_spec_names_the_steps_of_the_gate_still_to_take_in_order() {
    let steps = judge(Mode::Spec, &edit(&["src/lib.rs"]), Facts::default())
        .unwrap()
        .steps;
    assert_eq!(steps.len(), 4, "{steps:?}");
    assert!(steps[0].contains("loft check"));
    assert!(steps[1].contains("spec-change"));
    assert!(steps[2].contains("Send an approval"));
    assert!(steps[3].contains("Commit the files under `spec/` alone"));
    let viewed = at(Gate {
        approval: Approval::Open,
        ..PASSED
    });
    let breach = judge(Mode::Spec, &edit(&["src/lib.rs"]), viewed).unwrap();
    assert_eq!(breach.steps.len(), 2, "{:?}", breach.steps);
    assert!(breach.steps[0].contains("Wait for the person's decision"));
    let message = breach.message();
    assert!(
        message.starts_with("Loft guard `code-in-spec` (mode `spec`)"),
        "{message}"
    );
    assert!(message.contains("Next: 1. Wait"), "{message}");
}

#[test]
fn a_patch_of_spec_and_other_files_is_refused_and_one_of_either_alone_is_let_through() {
    let both = edit(&["spec/a.yaml", "src/lib.rs"]);
    for mode in [Mode::Build, Mode::Spec, Mode::Plan] {
        assert_eq!(
            rule(mode, &both, at(PASSED)),
            Some(Rule::SpecAndCodeInOneEdit)
        );
    }
    assert_eq!(
        rule(
            Mode::Build,
            &edit(&["spec/a.yaml", "spec/b.yaml"]),
            at(PASSED)
        ),
        None
    );
    let approved = planned(Plans {
        approved: true,
        ..Plans::default()
    });
    assert_eq!(
        rule(Mode::Build, &edit(&["src/a.rs", "src/b.rs"]), approved),
        None
    );
}

#[test]
fn a_commit_of_spec_and_other_files_is_refused_naming_the_spec_files_and_the_trace_and_yard_count_for_neither()
 {
    let mixed = commit(&["spec/a.yaml", "src/lib.rs"]);
    let breach = judge(Mode::Build, &mixed, at(PASSED)).unwrap();
    assert_eq!(breach.rule, Rule::SpecAndCodeInOneCommit);
    assert!(
        breach.steps[0].contains("spec/a.yaml"),
        "{:?}",
        breach.steps
    );
    let alone = commit(&["spec/a.yaml", "loft.trace.yaml", ".yard/feat/x/s.yaml"]);
    assert_eq!(rule(Mode::Spec, &alone, at(PASSED)), None);
    let code = commit(&["src/lib.rs", "loft.trace.yaml"]);
    assert_eq!(rule(Mode::Build, &code, Facts::default()), None);
}

#[test]
fn the_commit_of_a_publish_holds_neither_spec_nor_code_and_is_let_through() {
    for path in ["loft.lock.json", "spec/labels.yaml"] {
        assert_eq!(File::relative(path).place(), Place::Neither, "{path}");
    }
    let publish = commit(&["spec/labels.yaml", "loft.lock.json"]);
    assert_eq!(rule(Mode::Build, &publish, Facts::default()), None);
    assert_eq!(rule(Mode::Spec, &publish, Facts::default()), None);
}

#[test]
fn a_commit_of_spec_waits_for_the_checks_the_view_at_the_state_root_and_the_approval() {
    let commit = commit(&["spec/a.yaml"]);
    assert_eq!(rule(Mode::Spec, &commit, at(PASSED)), None);
    for gate in [
        Gate {
            checks_pass: Some(false),
            ..PASSED
        },
        Gate {
            checks_pass: None,
            ..PASSED
        },
        Gate {
            view_at_root: false,
            ..PASSED
        },
        Gate {
            approval: Approval::Unsent,
            ..PASSED
        },
        Gate {
            approval: Approval::Open,
            ..PASSED
        },
        Gate {
            approval: Approval::Rejected,
            ..PASSED
        },
    ] {
        assert_eq!(
            rule(Mode::Spec, &commit, at(gate)),
            Some(Rule::SpecCommitBeforeGate),
            "{gate:?}"
        );
    }
}

#[test]
fn a_commit_that_would_not_hold_spec_as_the_working_tree_does_is_refused_naming_the_paths() {
    let behind = Action::Commit {
        files: files(&["spec/a.yaml"]),
        left_behind: vec!["spec/b.yaml".to_owned(), "spec/c.yaml".to_owned()],
        ignored: Vec::new(),
    };
    for mode in [Mode::Build, Mode::Plan, Mode::Spec] {
        let breach = judge(mode, &behind, at(PASSED)).unwrap();
        assert_eq!(breach.rule, Rule::SpecCommitDiffersFromTree);
        assert!(breach.rule.hard());
        assert!(
            breach.steps[0].contains("git add spec/")
                && breach.steps[0].contains("spec/b.yaml, spec/c.yaml"),
            "{:?}",
            breach.steps
        );
    }
    let code = Action::Commit {
        files: files(&["src/lib.rs"]),
        left_behind: vec!["spec/b.yaml".to_owned()],
        ignored: vec!["spec/old.bak".to_owned()],
    };
    assert!(
        code.inert(),
        "a commit of no file under `spec/` is never judged"
    );
}

#[test]
fn a_commit_of_spec_while_git_ignores_a_file_under_it_is_refused_naming_the_file() {
    let ignoring = Action::Commit {
        files: files(&["spec/a.yaml"]),
        left_behind: Vec::new(),
        ignored: vec!["spec/old.bak".to_owned()],
    };
    for mode in [Mode::Build, Mode::Plan, Mode::Spec] {
        let breach = judge(mode, &ignoring, at(PASSED)).unwrap();
        assert_eq!(breach.rule, Rule::SpecCommitDiffersFromTree);
        assert!(
            breach.steps[0].contains("git ignores") && breach.steps[0].contains("spec/old.bak"),
            "{:?}",
            breach.steps
        );
        assert_eq!(breach.steps.len(), 2, "{:?}", breach.steps);
    }
    let both = Action::Commit {
        files: files(&["spec/a.yaml"]),
        left_behind: vec!["spec/b.yaml".to_owned()],
        ignored: vec!["spec/old.bak".to_owned()],
    };
    let steps = judge(Mode::Build, &both, at(PASSED)).unwrap().steps;
    assert!(
        steps[0].contains("spec/old.bak") && steps[1].contains("spec/b.yaml"),
        "{steps:?}"
    );
}

#[test]
fn a_pre_approval_takes_the_place_of_the_approval_and_of_no_other_step() {
    let commit = commit(&["spec/a.yaml"]);
    let preapproved = Gate {
        approval: Approval::Unsent,
        preapproved: true,
        ..PASSED
    };
    assert_eq!(rule(Mode::Spec, &commit, at(preapproved)), None);
    let unviewed = at(Gate {
        view_at_root: false,
        ..preapproved
    });
    let breach = judge(Mode::Spec, &commit, unviewed).unwrap();
    assert_eq!(breach.rule, Rule::SpecCommitBeforeGate);
    assert!(
        breach.steps.iter().all(|step| !step.contains("approval")),
        "{:?}",
        breach.steps
    );
    let unchecked = at(Gate {
        checks_pass: Some(false),
        ..preapproved
    });
    assert_eq!(
        rule(Mode::Spec, &commit, unchecked),
        Some(Rule::SpecCommitBeforeGate)
    );
}

#[test]
fn an_approval_in_spec_needs_a_view_at_the_state_root_and_one_in_build_or_plan_needs_none() {
    let unviewed = Facts::default();
    assert_eq!(
        rule(Mode::Spec, &Action::ApprovalSent, unviewed),
        Some(Rule::ApprovalWithoutView)
    );
    let viewed = at(Gate {
        view_at_root: true,
        ..Gate::default()
    });
    assert_eq!(rule(Mode::Spec, &Action::ApprovalSent, viewed), None);
    for mode in [Mode::Build, Mode::Plan] {
        assert_eq!(rule(mode, &Action::ApprovalSent, unviewed), None);
    }
}

#[test]
fn a_stage_made_active_or_a_plan_sent_is_refused_in_spec_alone() {
    for action in [Action::StageActive, Action::PlanSent] {
        assert_eq!(
            rule(Mode::Spec, &action, at(PASSED)),
            Some(Rule::StageOrPlanInSpec)
        );
        assert_eq!(rule(Mode::Build, &action, Facts::default()), None);
        assert_eq!(rule(Mode::Plan, &action, Facts::default()), None);
    }
}

#[test]
fn a_turn_in_spec_is_kept_going_once_until_an_approval_is_open_or_approved_or_pre_approved() {
    let end = Action::TurnEnd { kept_going: false };
    assert_eq!(
        rule(Mode::Spec, &end, Facts::default()),
        Some(Rule::TurnEndInSpec)
    );
    let again = Action::TurnEnd { kept_going: true };
    assert_eq!(rule(Mode::Spec, &again, Facts::default()), None);
    for approval in [Approval::Open, Approval::Approved] {
        let facts = at(Gate {
            approval,
            ..Gate::default()
        });
        assert_eq!(rule(Mode::Spec, &end, facts), None);
    }
    let preapproved = at(Gate {
        preapproved: true,
        ..Gate::default()
    });
    assert_eq!(rule(Mode::Spec, &end, preapproved), None);
    for mode in [Mode::Build, Mode::Plan] {
        assert_eq!(rule(mode, &end, Facts::default()), None);
    }
}

#[test]
fn an_edit_in_plan_is_refused_but_for_markdown_outside_spec_and_files_outside_the_tree() {
    let facts = Facts::default();
    assert_eq!(
        rule(Mode::Plan, &edit(&["spec/a.yaml"]), facts),
        Some(Rule::EditInPlan)
    );
    assert_eq!(
        rule(Mode::Plan, &edit(&["src/lib.rs"]), facts),
        Some(Rule::EditInPlan)
    );
    assert_eq!(rule(Mode::Plan, &edit(&["docs/plan.md"]), facts), None);
    assert_eq!(rule(Mode::Plan, &edit(&["docs/PLAN.MD"]), facts), None);
    assert_eq!(
        rule(Mode::Plan, &Action::Edit(vec![outside()]), facts),
        None
    );
    let waiting = planned(Plans {
        waiting: true,
        ..Plans::default()
    });
    let steps = judge(Mode::Plan, &edit(&["src/lib.rs"]), waiting)
        .unwrap()
        .steps;
    assert!(
        steps[0].contains("Wait for the person's decision on the plan"),
        "{steps:?}"
    );
    let unsent = judge(Mode::Plan, &edit(&["src/lib.rs"]), facts)
        .unwrap()
        .steps;
    assert!(unsent[0].contains("Send your plan"), "{unsent:?}");
}

#[test]
fn a_build_with_no_approved_plan_is_warned_once_in_a_stage_and_not_once_a_plan_is_approved() {
    let code = edit(&["src/lib.rs"]);
    let breach = judge(Mode::Build, &code, Facts::default()).unwrap();
    assert_eq!(breach.rule, Rule::BuildWithoutPlan);
    assert!(!breach.rule.hard());
    let warned = planned(Plans {
        warned_in_stage: true,
        ..Plans::default()
    });
    assert_eq!(rule(Mode::Build, &code, warned), None);
    let approved = planned(Plans {
        approved: true,
        ..Plans::default()
    });
    assert_eq!(rule(Mode::Build, &code, approved), None);
    assert_eq!(
        rule(Mode::Build, &edit(&["spec/a.yaml"]), Facts::default()),
        None
    );
}

#[test]
fn enforce_refuses_a_hard_breach_and_tells_of_a_soft_one_warn_tells_and_record_keeps() {
    let hard = judge(Mode::Spec, &Action::PlanSent, Facts::default()).unwrap();
    let soft = judge(Mode::Build, &edit(&["src/lib.rs"]), Facts::default()).unwrap();
    assert_eq!(Level::Enforce.respond(&hard), Response::Refuse);
    assert_eq!(Level::Enforce.respond(&soft), Response::Tell);
    assert_eq!(Level::Warn.respond(&hard), Response::Tell);
    assert_eq!(Level::Warn.respond(&soft), Response::Tell);
    assert_eq!(Level::Record.respond(&hard), Response::Record);
    assert_eq!(Level::Record.respond(&soft), Response::Record);
}

#[test]
fn no_level_is_enforce_and_an_unknown_one_is_enforce_and_named() {
    assert_eq!(Level::read(None), (Level::Enforce, None));
    assert_eq!(Level::read(Some("enforce")), (Level::Enforce, None));
    assert_eq!(Level::read(Some("warn")), (Level::Warn, None));
    assert_eq!(Level::read(Some("record")), (Level::Record, None));
    assert_eq!(
        Level::read(Some("strict")),
        (Level::Enforce, Some("strict".to_owned()))
    );
}

#[test]
fn an_inert_action_breaks_no_rule_in_any_mode_under_any_facts() {
    let inert = [
        edit(&["loft.trace.yaml", ".yard/feat/x.yaml"]),
        Action::Edit(vec![outside()]),
        commit(&["src/lib.rs"]),
        Action::TurnEnd { kept_going: true },
    ];
    for action in &inert {
        assert!(action.inert(), "{action:?}");
        for mode in [Mode::Build, Mode::Plan, Mode::Spec] {
            assert_eq!(
                rule(mode, action, Facts::default()),
                None,
                "{action:?} in {mode:?}"
            );
        }
    }
    for action in [
        edit(&["src/lib.rs"]),
        commit(&["spec/x.yaml"]),
        Action::TurnEnd { kept_going: false },
        Action::ApprovalSent,
    ] {
        assert!(!action.inert(), "{action:?}");
    }
}
