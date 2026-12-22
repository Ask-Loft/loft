//! The guard that keeps an Assembly's `spec/` to Specify: an edit or a commit of `spec/` at any
//! other station is refused whatever level the repository chose, and at Specify or on a plain
//! Yard Log only the rules of the agent's mode hold.

use yardlog::YardLog;
use yardlog::guards::{Action, Breach, Facts, File, Rule, judge};
use yardlog::modes::Mode;
use yardlog::strictness::{Level, Response};

use super::cycles::planned;
use super::{move_to, pass, started};

fn spec_edit() -> Action {
    Action::Edit(vec![File::relative("spec/products/shelf.yaml")])
}

fn commit(paths: &[&str]) -> Action {
    Action::Commit {
        files: paths.iter().map(|path| File::relative(path)).collect(),
        left_behind: Vec::new(),
        ignored: Vec::new(),
    }
}

fn judged(log: &YardLog, mode: Mode, action: &Action) -> Option<Breach> {
    let facts = Facts {
        assembly: log.assembly(),
        ..Facts::default()
    };
    judge(mode, action, facts)
}

fn rule(log: &YardLog, mode: Mode, action: &Action) -> Option<Rule> {
    judged(log, mode, action).map(|breach| breach.rule)
}

#[test]
fn an_edit_under_spec_at_order_is_refused_naming_the_station_and_the_way_back_to_specify() {
    let log = started();
    let breach = judged(&log, Mode::Build, &spec_edit()).unwrap();
    assert_eq!(breach.rule, Rule::SpecOutsideSpecify);
    let message = breach.message();
    assert!(message.contains("spec-outside-specify"), "{message}");
    assert!(message.contains("at `order`"), "{message}");
    assert!(message.contains("sent back to Specify"), "{message}");
}

#[test]
fn an_edit_under_spec_at_build_qa_or_ship_is_refused_in_every_mode() {
    let mut log = planned();
    let mut seen = Vec::new();
    for (next, seconds) in [
        (None, 0),
        (Some(("build", "qa")), 9),
        (Some(("qa", "ship")), 10),
    ] {
        if let Some((from, to)) = next {
            move_to(&mut log, from, to, seconds);
        }
        let station = log.assembly().unwrap().current().unwrap().station.clone();
        for mode in [Mode::Spec, Mode::Plan, Mode::Build] {
            let breach = judged(&log, mode, &spec_edit()).unwrap();
            assert_eq!(breach.rule, Rule::SpecOutsideSpecify);
            assert!(breach.message().contains(&format!("at `{station}`")));
        }
        seen.push(station.as_str().to_owned());
    }
    assert_eq!(seen, ["build", "qa", "ship"]);
}

#[test]
fn a_commit_that_changes_spec_past_specify_is_refused_and_one_of_other_files_is_not() {
    let log = planned();
    assert_eq!(
        rule(&log, Mode::Build, &commit(&["spec/products/shelf.yaml"])),
        Some(Rule::SpecOutsideSpecify)
    );
    assert_eq!(
        rule(
            &log,
            Mode::Build,
            &commit(&["spec/products/shelf.yaml", "src/shelf.rs"])
        ),
        Some(Rule::SpecOutsideSpecify)
    );
    assert_eq!(rule(&log, Mode::Build, &commit(&["src/shelf.rs"])), None);
}

#[test]
fn an_edit_under_spec_at_specify_is_held_only_to_the_rules_of_the_agent_s_mode() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    assert_eq!(rule(&log, Mode::Spec, &spec_edit()), None);
    assert_eq!(rule(&log, Mode::Build, &spec_edit()), None);
    assert_eq!(rule(&log, Mode::Plan, &spec_edit()), Some(Rule::EditInPlan));
}

#[test]
fn an_edit_under_spec_on_a_plain_yard_log_is_held_only_to_the_rules_of_the_agent_s_mode() {
    let plain = Facts::default();
    assert_eq!(judge(Mode::Build, &spec_edit(), plain), None);
    assert_eq!(
        judge(Mode::Plan, &spec_edit(), plain).map(|breach| breach.rule),
        Some(Rule::EditInPlan)
    );
}

#[test]
fn the_rule_refuses_whatever_level_the_repository_chose_where_a_soft_rule_does_not() {
    let breach = judged(&started(), Mode::Build, &spec_edit()).unwrap();
    for level in [Level::Enforce, Level::Warn, Level::Record] {
        assert_eq!(level.respond(&breach), Response::Refuse, "{level:?}");
    }
    let hard = Breach {
        rule: Rule::CodeInSpec,
        ..breach
    };
    assert_eq!(Level::Warn.respond(&hard), Response::Tell);
    assert_eq!(Level::Record.respond(&hard), Response::Record);
}
