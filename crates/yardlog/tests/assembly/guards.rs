//! The guard that keeps an Assembly's `spec/` to Specify: an edit or a commit of `spec/` at any
//! other station is refused whatever level the repository chose, but for a commit of `spec/`
//! alone that holds the state root the Assembly's spec diff was pinned at, as the commit made after
//! the person approved it does; at Specify or on a plain Yard Log only the rules of the agent's
//! mode hold. While a rebase or a merge of the base is stopped, an edit of files under `spec/` git
//! holds as unmerged, and a commit of the paths it brings, go through at any station. And the
//! guards that hold a rebase, a merge or a pull of the base: at Build while a task is active,
//! naming it, and at Specify, QA and Ship unless the person chose a rebase for it.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::base_move::{Asked, BaseFacts, answered, rebase_chosen};
use yardlog::guards::{
    Action, Breach, Facts, File, Follow, Gate, Integration, Rule, Stop, Unseen, active_tasks, judge,
};
use yardlog::log::Given;
use yardlog::modes::Mode;
use yardlog::strictness::{Level, Response};
use yardlog::write::Context;
use yardlog::write::respond::{self, Reply};

use super::cycles::planned;
use super::{facts, move_to, pass, started, try_write_given, work, write};
use crate::common::{context, handle, main_agent, person};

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
fn a_commit_of_spec_past_specify_holding_the_pinned_state_root_goes_through_and_nothing_else_does()
{
    let log = planned();
    let at = |pinned_at_root| Facts {
        assembly: log.assembly(),
        gate: Gate {
            pinned_at_root,
            ..Gate::default()
        },
        ..Facts::default()
    };
    let judged = |action: &Action, pinned| judge(Mode::Build, action, at(pinned)).map(|b| b.rule);
    let spec = commit(&["spec/products/shelf.yaml"]);
    assert_eq!(judged(&spec, true), None);
    assert_eq!(judged(&spec, false), Some(Rule::SpecOutsideSpecify));
    let with_code = commit(&["spec/products/shelf.yaml", "src/shelf.rs"]);
    assert_eq!(judged(&with_code, true), Some(Rule::SpecAndCodeInOneCommit));
    let partial = Action::Commit {
        files: vec![File::relative("spec/products/shelf.yaml")],
        left_behind: vec!["spec/products/lend.yaml".to_owned()],
        ignored: Vec::new(),
    };
    assert_eq!(
        judged(&partial, true),
        Some(Rule::SpecCommitDiffersFromTree)
    );
    assert_eq!(judged(&spec_edit(), true), Some(Rule::SpecOutsideSpecify));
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

/// The facts of `log` while a rebase or a merge of its base is stopped, git holding `unmerged` as
/// unmerged, and a commit that continues it holding under `spec/` any of `continued`.
fn stopped<'a>(log: &'a YardLog, (unmerged, continued): (&'a [String], &'a [String])) -> Facts<'a> {
    Facts {
        assembly: log.assembly(),
        stopped: Some(Stop {
            unmerged,
            continued,
            changed: &[],
        }),
        ..Facts::default()
    }
}

#[test]
fn while_a_rebase_or_a_merge_is_stopped_an_edit_of_unmerged_spec_files_goes_through_past_specify() {
    let log = planned();
    let unmerged = [
        "spec/products/shelf.yaml".to_owned(),
        "src/shelf.rs".to_owned(),
    ];
    let facts = stopped(&log, (&unmerged, &unmerged));
    assert_eq!(judge(Mode::Build, &spec_edit(), facts), None);
    let merged = File::relative("spec/products/lend.yaml");
    for files in [
        vec![merged.clone()],
        vec![File::relative("spec/products/shelf.yaml"), merged],
    ] {
        let breach = judge(Mode::Build, &Action::Edit(files), facts).map(|b| b.rule);
        assert_eq!(breach, Some(Rule::SpecOutsideSpecify));
    }
    assert_eq!(
        rule(&log, Mode::Build, &spec_edit()),
        Some(Rule::SpecOutsideSpecify),
        "with nothing stopped"
    );
}

#[test]
fn while_a_rebase_or_a_merge_is_stopped_a_commit_of_the_spec_paths_it_brings_continues_it_at_any_station()
 {
    let brought = ["spec/products/shelf.yaml".to_owned()];
    let spec = commit(&["spec/products/shelf.yaml", "src/shelf.rs"]);
    let more = commit(&["spec/products/shelf.yaml", "spec/products/lend.yaml"]);
    let log = planned();
    let facts = stopped(&log, (&[], &brought));
    assert_eq!(judge(Mode::Build, &spec, facts), None);
    let judged = judge(Mode::Build, &more, facts).map(|breach| breach.rule);
    assert_eq!(
        judged,
        Some(Rule::SpecOutsideSpecify),
        "a path it does not bring"
    );
    assert_eq!(
        rule(&log, Mode::Build, &spec),
        Some(Rule::SpecOutsideSpecify),
        "with nothing stopped"
    );
    // At Specify, the rules of the spec gate hold no commit that continues it either.
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    let facts = stopped(&log, (&[], &brought));
    assert_eq!(judge(Mode::Spec, &spec, facts), None);
    let judged = judge(Mode::Spec, &more, facts).map(|breach| breach.rule);
    assert_eq!(
        judged,
        Some(Rule::SpecCommitBeforeGate),
        "a path it does not bring"
    );
}

#[test]
fn while_a_rebase_or_a_merge_is_stopped_an_agent_in_spec_edits_the_code_files_it_changes() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    let changed = ["crates/shelf/tests/files.rs".to_owned()];
    let facts = Facts {
        assembly: log.assembly(),
        stopped: Some(Stop {
            unmerged: &[],
            continued: &[],
            changed: &changed,
        }),
        ..Facts::default()
    };
    let edit = |path: &str| Action::Edit(vec![File::relative(path)]);
    assert_eq!(
        judge(Mode::Spec, &edit("crates/shelf/tests/files.rs"), facts),
        None
    );
    let other = judge(Mode::Spec, &edit("src/lend.rs"), facts).map(|breach| breach.rule);
    assert_eq!(other, Some(Rule::CodeInSpec), "a file the stop leaves");
    let unstopped = stopped(&log, (&[], &[]));
    let judged = judge(Mode::Spec, &edit("crates/shelf/tests/files.rs"), unstopped);
    assert_eq!(judged.map(|breach| breach.rule), Some(Rule::CodeInSpec));
}

/// A rebase, a merge or a pull `by` of `origin/develop`, chosen by the person where `chosen` says,
/// while the tasks `active` are active.
fn follow(by: Integration, chosen: bool, active: &[String]) -> Action {
    Action::FollowBase(Follow {
        by,
        base: "origin/develop".to_owned(),
        chosen,
        active: active.to_vec(),
        unseen: None,
    })
}

const ALL: [Integration; 3] = [Integration::Rebase, Integration::Merge, Integration::Pull];

#[test]
fn a_rebase_or_a_merge_of_the_base_at_build_is_refused_while_a_task_is_active_naming_it() {
    let mut log = planned();
    assert_eq!(active_tasks(&log), Vec::<String>::new());
    for by in ALL {
        assert_eq!(rule(&log, Mode::Build, &follow(by, false, &[])), None);
    }
    write(
        &mut log,
        &json!([work("active")]),
        &context(&main_agent(), 8),
    );
    let active = active_tasks(&log);
    assert_eq!(active, ["`work` (\"Build the shelf\")"]);
    // The person's choice of a rebase does not lift the task's hold.
    let breach = judged(
        &log,
        Mode::Build,
        &follow(Integration::Merge, true, &active),
    )
    .unwrap();
    assert_eq!(breach.rule, Rule::FollowBaseMidTask);
    let message = breach.message();
    for words in [
        "`follow-base-mid-task`",
        "`git merge` would bring the base `origin/develop`",
        "the task `work` (\"Build the shelf\") is active",
        "Next: 1. Finish the task `work`",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
    for level in [Level::Enforce, Level::Warn, Level::Record] {
        assert_eq!(level.respond(&breach), Response::Refuse, "{level:?}");
    }
}

#[test]
fn a_rebase_onto_the_base_at_order_goes_through() {
    let log = started();
    let active = ["`t1` (\"t1\")".to_owned()];
    for by in ALL {
        assert_eq!(rule(&log, Mode::Build, &follow(by, false, &active)), None);
    }
}

#[test]
fn a_rebase_of_the_base_at_specify_qa_or_ship_is_refused_unless_the_person_chose_it() {
    let mut specify = started();
    pass(&mut specify, "order", "intent-agreed", 1);
    move_to(&mut specify, "order", "specify", 3);
    let mut qa = planned();
    move_to(&mut qa, "build", "qa", 9);
    let mut ship = qa.clone();
    move_to(&mut ship, "qa", "ship", 10);
    for (log, station) in [(&specify, "specify"), (&qa, "qa"), (&ship, "ship")] {
        for by in ALL {
            let breach = judged(log, Mode::Build, &follow(by, false, &[])).unwrap();
            assert_eq!(breach.rule, Rule::FollowBaseUnasked, "{station}");
            let message = breach.message();
            assert!(message.contains(&format!("at `{station}`")), "{message}");
            assert!(message.contains("base-move question"), "{message}");
            assert!(message.contains("`Rebase`"), "{message}");
            assert_eq!(Level::Record.respond(&breach), Response::Refuse);
            let pulls = message.contains("rather than pull");
            assert_eq!(pulls, by == Integration::Pull, "{message}");
        }
        let chosen = follow(Integration::Rebase, true, &[]);
        assert_eq!(rule(log, Mode::Build, &chosen), None, "{station}");
    }
}

#[test]
fn a_refused_rebase_of_the_base_that_cannot_be_seen_before_it_runs_says_how_a_chosen_one_is_seen() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    let refused = |unseen: Option<Unseen>| {
        let action = Action::FollowBase(Follow {
            by: Integration::Rebase,
            base: "origin/develop".to_owned(),
            chosen: false,
            active: Vec::new(),
            unseen,
        });
        judged(&log, Mode::Build, &action).unwrap().message()
    };
    let word = "$(git rev-parse origin/develop)";
    let expanded = refused(Some(Unseen::Unread(word.to_owned())));
    let literally = format!("name the base or the commit literally rather than as `{word}`");
    assert!(expanded.contains(&literally), "{expanded}");
    let fetched = refused(Some(Unseen::Fetched));
    assert!(
        fetched.contains("fetch the base in a call of its own and rebase in the next"),
        "{fetched}"
    );
    // Both still say to ask the person, who may not have chosen a rebase yet.
    for message in [&expanded, &fetched] {
        assert!(message.contains("base-move question"), "{message}");
    }
    let seen = refused(None);
    assert!(
        !seen.contains("literally") && !seen.contains("call of its own"),
        "{seen}"
    );
}

#[test]
fn the_commits_the_person_answered_with_a_rebase_are_those_whose_answer_chose_one() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    let on_base = Asked {
        on_base: true,
        ..Asked::default()
    };
    let asked = ["b1", "b2", "b3"].map(|commit| (commit.to_owned(), on_base.clone()));
    let facts = yardlog::write::Facts {
        base: BaseFacts {
            asked: BTreeMap::from(asked),
            ..BaseFacts::default()
        },
        ..facts()
    };
    let question = |id: &str, commit: &str| {
        json!({"id": id, "kind": "question", "stage": "qa", "header": "Base",
               "prompt": "The base moved.", "baseMove": commit})
    };
    let batch = json!([
        question("q1", "b1"),
        question("q2", "b2"),
        question("q3", "b3")
    ]);
    let sending = Context {
        send: true,
        ..context(&main_agent(), 10)
    };
    try_write_given(&mut log, &batch, &sending, &facts).unwrap();
    let replies = [
        ("q1", "Rebase"),
        ("q2", "Go on"),
        ("q3", "Rebase and go back to Build"),
    ]
    .map(|(id, label)| Reply {
        block: log.find(&handle(id)).unwrap().key,
        given: Given::Answer {
            chosen: vec![label.to_owned()],
            words: None,
            notes: None,
        },
    });
    respond::answer_with(&mut log, &replies, &person(Channel::Page, 11), &facts).unwrap();
    assert_eq!(answered(&log).collect::<Vec<_>>(), ["b1", "b2", "b3"]);
    assert_eq!(rebase_chosen(&log).collect::<Vec<_>>(), ["b1", "b3"]);
}

#[test]
fn words_that_name_a_base_move_option_choose_it_for_the_follow_base_guard_and_the_station_it_names()
{
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    let on_base = Asked {
        on_base: true,
        ..Asked::default()
    };
    let facts = yardlog::write::Facts {
        base: BaseFacts {
            asked: BTreeMap::from([("b1".to_owned(), on_base)]),
            ..BaseFacts::default()
        },
        ..facts()
    };
    let batch = json!([{"id": "q1", "kind": "question", "stage": "qa", "header": "Base",
                        "prompt": "The base moved.", "baseMove": "b1"}]);
    let sending = Context {
        send: true,
        ..context(&main_agent(), 10)
    };
    try_write_given(&mut log, &batch, &sending, &facts).unwrap();
    let reply = Reply {
        block: log.find(&handle("q1")).unwrap().key,
        given: Given::Answer {
            chosen: Vec::new(),
            words: Some(" rebase AND go back to build ".to_owned()),
            notes: None,
        },
    };
    respond::answer_with(&mut log, &[reply], &person(Channel::Terminal, 11), &facts).unwrap();
    assert_eq!(rebase_chosen(&log).collect::<Vec<_>>(), ["b1"]);
    let current = log.assembly().unwrap().current().unwrap();
    assert_eq!(current.station.as_str(), "build");
}
