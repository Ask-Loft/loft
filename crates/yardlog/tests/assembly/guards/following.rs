//! The guards that hold a rebase, a merge or a pull of the base: at Build while a task is active,
//! naming it, and between two tasks where its move cannot be measured, whatever the person chose,
//! or changes what the intent or the approved spec diff agreed, naming the nodes it changes; and at
//! Specify, QA and Ship; each but the first two unless the person chose a rebase for it.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::Key;
use yardlog::actor::act::Channel;
use yardlog::assembly::base_move::{Asked, BaseFacts, answered, rebase_chosen};
use yardlog::guards::{Action, Follow, Integration, Rule, Unseen, active_tasks};
use yardlog::log::Given;
use yardlog::modes::Mode;
use yardlog::record::body::TouchedNode;
use yardlog::strictness::{Level, Response};
use yardlog::write::Context;
use yardlog::write::respond::{self, Reply};

use super::super::cycles::planned;
use super::super::{facts, move_to, pass, started, try_write_given, work, write};
use super::{judged, rule};
use crate::common::{context, handle, main_agent, person};

/// A rebase, a merge or a pull `by` of `origin/develop`, read before it runs, while no task is
/// active, whose move changes nothing agreed and which the person has not chosen.
fn base(by: Integration) -> Follow {
    Follow {
        by,
        base: "origin/develop".to_owned(),
        chosen: false,
        active: Vec::new(),
        unseen: None,
        changes: Vec::new(),
    }
}

/// [`base`], chosen by the person where `chosen` says, while the tasks `active` are active.
fn follow(by: Integration, chosen: bool, active: &[String]) -> Action {
    changing(by, chosen, active, &[])
}

/// [`follow`], whose move changes `changes` of what was agreed.
fn changing(by: Integration, chosen: bool, active: &[String], changes: &[TouchedNode]) -> Action {
    Action::FollowBase(Follow {
        chosen,
        active: active.to_vec(),
        changes: changes.to_vec(),
        ..base(by)
    })
}

const ALL: [Integration; 3] = [Integration::Rebase, Integration::Merge, Integration::Pull];

#[test]
fn a_rebase_or_a_merge_of_the_base_at_build_is_refused_while_a_task_is_active_naming_it() {
    let mut log = planned();
    assert_eq!(active_tasks(&log), Vec::<String>::new());
    // With no task active, a measured move that changes nothing agreed goes through; a pull's own
    // fetch moves the base before it can be measured, so a pull is refused.
    for by in ALL {
        let refused = (by == Integration::Pull).then_some(Rule::FollowBaseUnasked);
        assert_eq!(rule(&log, Mode::Build, &follow(by, false, &[])), refused);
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
fn a_rebase_or_a_merge_of_the_base_at_build_whose_move_changes_what_was_agreed_waits_on_the_person()
{
    let log = planned();
    let absent = TouchedNode {
        key: Key::mint(),
        kind: "criterion".to_owned(),
        name: "Removing an absent book changes nothing.".to_owned(),
    };
    let changes = [absent.clone()];
    // A pull's move is never measured, so only a rebase or a merge can change what was agreed.
    for by in [Integration::Rebase, Integration::Merge] {
        let breach = judged(&log, Mode::Build, &changing(by, false, &[], &changes)).unwrap();
        assert_eq!(breach.rule, Rule::FollowBaseUnasked);
        let message = breach.message();
        let named = format!(
            "the spec nodes criterion \"{}\" (`{}`)",
            absent.name, absent.key
        );
        for words in [
            "`follow-base-unasked`",
            "changes what the intent or the approved spec diff agreed",
            &named,
            "base-move question",
            "`Rebase`",
        ] {
            assert!(message.contains(words), "{words}: {message}");
        }
        assert_eq!(Level::Record.respond(&breach), Response::Refuse);
    }
    let chosen = changing(Integration::Merge, true, &[], &changes);
    assert_eq!(rule(&log, Mode::Build, &chosen), None);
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
            unseen,
            ..base(Integration::Rebase)
        });
        judged(&log, Mode::Build, &action).unwrap().message()
    };
    let word = "$(git rev-parse origin/develop)";
    let expanded = refused(Some(Unseen::Unread(word.to_owned())));
    let literally = format!("Name the base or the commit literally rather than as `{word}`");
    assert!(expanded.contains(&literally), "{expanded}");
    let fetched = refused(Some(Unseen::Fetched));
    assert!(
        fetched.contains("Fetch the base in a call of its own and rebase or merge in the next"),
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
fn a_rebase_merge_or_pull_at_build_whose_move_cannot_be_measured_is_refused_whatever_the_person_chose_saying_how_to_measure_it()
 {
    let log = planned();
    let follow = |by: Integration, unseen: Option<Unseen>, active: &[String]| {
        Action::FollowBase(Follow {
            unseen,
            chosen: true,
            active: active.to_vec(),
            ..base(by)
        })
    };
    let word = "$BASE";
    let git_says = "`git merge-base HEAD origin/develop` failed: fatal: bad object";
    let cases = [
        (
            Integration::Pull,
            None,
            "Fetch the base and rebase onto it as fetched, rather than pull".to_owned(),
        ),
        (
            Integration::Rebase,
            Some(Unseen::Fetched),
            "Fetch the base in a call of its own and rebase or merge in the next".to_owned(),
        ),
        (
            Integration::Merge,
            Some(Unseen::Unread(word.to_owned())),
            format!("Name the base or the commit literally rather than as `{word}`"),
        ),
        (
            Integration::Rebase,
            Some(Unseen::Unmeasured(git_says.to_owned())),
            format!("since git cannot measure it: {git_says}. "),
        ),
        (
            Integration::Merge,
            Some(Unseen::Unfetched("origin/develop".to_owned())),
            "rebase or merge onto it as fetched, `origin/develop`, in the next".to_owned(),
        ),
    ];
    for (by, unseen, how) in cases {
        let breach = judged(&log, Mode::Build, &follow(by, unseen.clone(), &[])).unwrap();
        assert_eq!(breach.rule, Rule::FollowBaseUnasked);
        assert_eq!(Level::Record.respond(&breach), Response::Refuse);
        let message = breach.message();
        for words in [
            "`follow-base-unasked`",
            "its move cannot be measured before it runs",
            "whatever the person chose",
            &how,
        ] {
            assert!(message.contains(words), "{words}: {message}");
        }
        // No answer of the person lets it through, so the refusal does not say to ask them.
        assert!(!message.contains("base-move question"), "{message}");
        // An active task holds it first, naming the task.
        let active = ["`t1` (\"t1\")".to_owned()];
        let mid_task = judged(&log, Mode::Build, &follow(by, unseen, &active)).unwrap();
        assert_eq!(mid_task.rule, Rule::FollowBaseMidTask);
    }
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
