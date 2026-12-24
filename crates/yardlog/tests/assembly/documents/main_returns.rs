//! A main Assembly's returns reaching its sub-assemblies: its return to Specify asks each
//! sub-assembly at work to pause, the return its cause, which the sub-assembly records naming the
//! return and its reason, and which the person neither resumes nor pauses over; its spec diff
//! approved again names each part's nodes that the revised spec diff changed, and each
//! sub-assembly resumes, at its station where its part is unchanged, as it goes back to Specify
//! where it changed, with the main's approval and the person as the return's reason. A shipped or
//! dropped sub-assembly is left as it is.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::parts::{self, Contents, Pinned, Revised, Revisions};
use yardlog::assembly::reach::{MainApproval, MainHold, Reach, at_work, reached};
use yardlog::assembly::standing::State;
use yardlog::assembly::{Facts, HeldPart};
use yardlog::guards::{Action, Facts as Judged, Rule, judge};
use yardlog::modes::Mode;
use yardlog::record::assembly::{Cause, Dropped, MainReturn, PausedBy};
use yardlog::record::body::Verdict;
use yardlog::write::back::{Back, back};
use yardlog::write::pause::{Hold, Unheld, pause, resume};
use yardlog::write::reached::{approve, hold};
use yardlog::write::respond;
use yardlog::write::split::record_merged;
use yardlog::write::start::Start;
use yardlog::write::sub_assembly::{self, from_main, record_started};
use yardlog::{Actor, Channel, Key, YardLog};

use super::parts::{DOOR, FITS, HOLD, HOLDS, OPENS, SHELF, report, send_spec};
use super::sub_assembly_start::{SUB, main_planned, started_sub};
use crate::assembly::{
    STATE_ROOT, decide, facts, move_to, read_back, rejection, send, try_write_given, view, write,
};
use crate::common::{at, context, handle, main_agent, person};

/// The door's sub-assembly's branch.
const DOOR_BRANCH: &str = "feat/the-door";

/// Why the person sends the main back.
pub(super) const REASON: &str = "The shelf holds no more than it fits.";

fn ada() -> Actor {
    Actor::Person {
        name: "Ada".to_owned(),
        email: "ada@example.com".to_owned(),
    }
}

/// The sub-assembly of `main`'s task `door`, started on [`DOOR_BRANCH`].
fn door_started(main: &YardLog) -> YardLog {
    let start = Start {
        branch: DOOR_BRANCH.to_owned(),
        base: "develop".to_owned(),
        name: None,
        at: at(20),
        agent: main_agent(),
        head: Some("c9".to_owned()),
    };
    sub_assembly::start(&start, &from_main(main, "door").unwrap())
        .unwrap()
        .0
}

/// `sub`, its view at Specify holding its part of `main`'s approved spec diff, at Build.
fn building(main: &YardLog, mut sub: YardLog) -> YardLog {
    let held = HeldPart {
        view: handle("view"),
        accepted: parts::taken(main, &sub).unwrap().accepted,
    };
    let given = Facts {
        part: Some(held),
        ..facts()
    };
    let batch = json!([view("view", "specify")]);
    try_write_given(&mut sub, &batch, &context(&main_agent(), 22), &given).unwrap();
    move_to(&mut sub, "specify", "build", 23);
    sub
}

/// The main of [`main_planned`], its sub-assemblies of the shelf and the door started, each at
/// Build, and recorded in its tasks: the main, the shelf's and the door's.
pub(super) fn split() -> (YardLog, YardLog, YardLog) {
    let mut main = main_planned();
    let (shelf, door) = (started_sub(&main), door_started(&main));
    for (task, sub, branch) in [("shelf", &shelf, SUB), ("door", &door, DOOR_BRANCH)] {
        let key = main.find(&handle(task)).unwrap().key;
        let started = (sub.root.key, branch);
        record_started(&mut main, key, started, (&main_agent(), at(24))).unwrap();
    }
    let (shelf, door) = (building(&main, shelf), building(&main, door));
    (main, shelf, door)
}

/// `main` sent back to Specify by the person at 30 seconds, in the chat, and what the return asks
/// of its sub-assemblies.
fn sent_back(main: &mut YardLog) -> MainHold {
    let since = main.root.revision;
    let asked = Back {
        to: "specify".to_owned(),
        reason: REASON.to_owned(),
        at: at(30),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(main, &asked, &facts()).unwrap();
    match reached(main, since, unchanged()) {
        Some(Reach::Hold(held)) => held,
        other => panic!("the return asks no pause: {other:?}"),
    }
}

/// A comparison of the two pinned commits that finds no node's content changed.
pub(super) fn unchanged() -> impl FnOnce(&Pinned<'_>) -> Contents {
    |_| Ok(BTreeSet::new())
}

/// [`approved_again_with`], no node's content changed between the two pinned commits: what the
/// approval asks, by each sub-assembly's number.
fn approved_again(main: &mut YardLog) -> (MainApproval, BTreeMap<u32, Vec<Revised>>) {
    let (approval, revised) = approved_again_with(main, unchanged());
    assert_eq!(revised.uncompared, None);
    (approval, revised.parts)
}

/// `main`, sent back, its revised spec diff, which removes the shelf's criterion `FITS` and
/// leaves the door's part as it was, recorded in a view and an approval of their own and approved
/// by the person on the page, the nodes' content compared as `contents` finds it: what the
/// approval asks of its sub-assemblies.
fn approved_again_with(
    main: &mut YardLog,
    contents: impl FnOnce(&Pinned<'_>) -> Contents,
) -> (MainApproval, Revisions) {
    let revised = report(
        &[
            (HOLD, Touch::Changed),
            (HOLDS, Touch::Changed),
            (FITS, Touch::Removed),
            (OPENS, Touch::Changed),
        ],
        &[],
    );
    let named: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[DOOR])];
    send_spec(main, ("again", "spec-2"), &revised, &named, 31).unwrap();
    let since = main.root.revision;
    decide(main, "spec-2", Verdict::Approved, 32, &facts());
    match reached(main, since, contents) {
        Some(Reach::Approved { approval, revised }) => (approval, revised),
        other => panic!("the approval asks nothing: {other:?}"),
    }
}

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

/// The person's pause or resume of a sub-assembly at 40 seconds, asked in the chat.
fn by_hand() -> Hold {
    Hold {
        at: at(40),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
        reason: None,
    }
}

#[test]
fn a_main_sent_back_to_specify_asks_each_sub_assembly_at_work_to_pause_by_its_return() {
    let (mut main, shelf, door) = split();
    let numbers = |main: &YardLog| -> Vec<(u32, String)> {
        (at_work(main).into_iter())
            .map(|sub| (sub.number, sub.started.branch))
            .collect()
    };
    let expected = vec![(1, SUB.to_owned()), (2, DOOR_BRANCH.to_owned())];
    assert_eq!(numbers(&main), expected);
    assert_eq!(at_work(&main)[0].started.key, shelf.root.key);
    assert_eq!(at_work(&main)[1].started.key, door.root.key);
    let since = main.root.revision;
    let note = json!([{"id": "n1", "kind": "note", "stage": "build", "title": "Seen",
                       "markdown": "Seen."}]);
    write(&mut main, &note, &context(&main_agent(), 25));
    assert_eq!(
        reached(&main, since, unchanged()),
        None,
        "a write that sends nothing back"
    );
    let held = sent_back(&mut main);
    let back = main.assembly().unwrap().returns.last().unwrap();
    let by = MainReturn {
        main: main.root.key,
        back: back.key,
    };
    assert_eq!(held.by, by);
    assert_eq!(held.reason, REASON);
    assert_eq!((held.at, &held.actor), (at(30), &ada()));
    assert_eq!(held.recorder, Some(main_agent()));
    assert_eq!(numbers(&main), expected);
}

#[test]
fn a_rejection_that_sends_the_main_back_to_order_asks_each_sub_assembly_at_work_to_pause_too() {
    let (mut main, _, _) = split();
    let ask = json!([{"id": "look", "kind": "approval", "stage": "build", "title": "Look",
                      "markdown": "The shelf, built."}]);
    send(&mut main, &ask, 28);
    let look = main.find(&handle("look")).unwrap().key;
    let since = main.root.revision;
    let reply = rejection(look, Some("order"), Some(REASON));
    respond::answer_with(&mut main, &[reply], &person(Channel::Page, 29), &facts()).unwrap();
    let Some(Reach::Hold(held)) = reached(&main, since, unchanged()) else {
        panic!("the rejection asks no pause");
    };
    let back = main.assembly().unwrap().returns.last().unwrap();
    assert_eq!(back.to.as_str(), "order");
    assert_eq!(held.by.back, back.key);
    assert_eq!(
        (held.reason.as_str(), held.channel),
        (REASON, Some(Channel::Page))
    );
}

#[test]
fn a_sub_assembly_paused_by_its_main_s_return_names_the_return_and_its_reason() {
    let (mut main, mut shelf, _) = split();
    let held = sent_back(&mut main);
    let revision = shelf.root.revision;
    let (key, recorded) = hold(&mut shelf, &held, &facts(), false).unwrap();
    assert!(recorded);
    assert_eq!(shelf.root.revision, revision + 1, "one Act of its own");
    let pause = shelf.assembly().unwrap().open_pause().unwrap();
    assert_eq!(pause.key, key);
    assert_eq!(Cause::from(pause.by), Cause::Main);
    assert_eq!(pause.by, PausedBy::Main(held.by));
    assert_eq!(pause.reason.as_deref(), Some(REASON));
    assert_eq!((pause.deed.act.at, &pause.deed.act.actor), (at(30), &ada()));
    assert_eq!(pause.deed.channel, Some(Channel::Terminal));
    assert_eq!(pause.head.as_deref(), Some("c1"));
    assert_eq!(at_station(&shelf), "build", "it stays at its station");
    let state = yardlog::assembly::standing::standing(&shelf, false).unwrap();
    assert_eq!(state.state, State::Paused);
    assert_eq!(read_back(&shelf), shelf);
    let mut again = shelf.clone();
    assert_eq!(hold(&mut again, &held, &facts(), false), Ok((key, false)));
    assert_eq!(again, shelf, "a sub-assembly paused by its main already");
}

#[test]
fn the_person_neither_resumes_nor_pauses_a_sub_assembly_its_main_s_return_paused() {
    let (mut main, mut shelf, _) = split();
    let held = sent_back(&mut main);
    hold(&mut shelf, &held, &facts(), false).unwrap();
    for act in [resume, pause] {
        let mut asked = shelf.clone();
        let refused = act(&mut asked, &by_hand(), &facts(), false).unwrap_err();
        assert_eq!(refused, Unheld::HeldByMain);
        let said = refused.to_string();
        assert!(
            said.contains("resumes by itself once the person approves the main's spec diff again"),
            "{said}"
        );
        assert_eq!(asked, shelf, "a refusal records nothing");
    }
}

#[test]
fn each_tool_call_of_a_sub_assembly_its_main_s_return_paused_is_refused_saying_how_it_resumes() {
    let (mut main, mut shelf, _) = split();
    let held = sent_back(&mut main);
    hold(&mut shelf, &held, &facts(), false).unwrap();
    let facts = Judged {
        assembly: shelf.assembly(),
        ..Judged::default()
    };
    let breach = judge(Mode::Build, &Action::ToolCall, facts).unwrap();
    assert_eq!(breach.rule, Rule::AssemblyPaused);
    let message = breach.message();
    for words in [
        "sent this sub-assembly's main Assembly back",
        REASON,
        "resumes by itself once the person approves the main Assembly's revised spec diff",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
    assert!(!message.contains("loft yard assembly resume"), "{message}");
}

#[test]
fn the_main_s_spec_diff_approved_again_names_the_nodes_it_changed_in_each_part() {
    let (mut main, _, _) = split();
    sent_back(&mut main);
    let (approval, revised) = approved_again(&mut main);
    assert_eq!(approval.main, main.root.key);
    assert_eq!(
        approval.person,
        ("Ada".to_owned(), "ada@example.com".to_owned())
    );
    assert_eq!((approval.at, approval.channel), (at(32), Channel::Page));
    let fits = Revised {
        key: Key::parse(FITS).unwrap(),
        kind: "criterion".to_owned(),
        name: "It fits the wall.".to_owned(),
        touch: Some(Touch::Removed),
    };
    assert_eq!(revised, BTreeMap::from([(1, vec![fits]), (2, Vec::new())]));
    let again = parts::revised(&main, unchanged()).unwrap();
    assert_eq!(again.parts, revised);
}

#[test]
fn a_node_whose_own_content_changed_at_the_pinned_commits_counts_as_changed_in_its_part() {
    let (mut main, _, _) = split();
    sent_back(&mut main);
    let opens = Key::parse(OPENS).unwrap();
    let mut asked = None;
    let (_, revised) = approved_again_with(&mut main, |pinned| {
        asked = Some(pinned.clone().keys);
        assert_eq!(pinned.before, (Some("0123abc"), STATE_ROOT));
        assert_eq!(pinned.last, (Some("0123abc"), STATE_ROOT));
        Ok(BTreeSet::from([opens]))
    });
    let keys: BTreeSet<Key> = (([HOLD, HOLDS, FITS, OPENS].into_iter()).map(Key::parse))
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(asked, Some(keys), "the keys of every part's nodes");
    let door = Revised {
        key: opens,
        kind: "criterion".to_owned(),
        name: "It opens both ways.".to_owned(),
        touch: Some(Touch::Changed),
    };
    assert_eq!(
        revised.parts[&2],
        [door],
        "the same name, its content changed"
    );
    assert_eq!(revised.uncompared, None);
    let unread = parts::revised(&main, |_| Err("`spec/` does not read".to_owned())).unwrap();
    assert_eq!(unread.parts[&2], [], "compared by the reports alone");
    assert_eq!(unread.parts[&1], revised.parts[&1]);
    assert_eq!(unread.uncompared.as_deref(), Some("`spec/` does not read"));
}

#[test]
fn a_sub_assembly_whose_part_changed_resumes_as_it_goes_back_to_specify_for_the_main_s_approval() {
    let (mut main, mut shelf, _) = split();
    let held = sent_back(&mut main);
    let (paused, _) = hold(&mut shelf, &held, &facts(), false).unwrap();
    let (approval, revised) = approved_again(&mut main);
    let revision = shelf.root.revision;
    let approved = approve(&mut shelf, &approval, &revised[&1], &facts(), false).unwrap();
    assert_eq!(approved.resumed, Some(paused));
    let Some(Ok(returned)) = approved.back else {
        panic!("not sent back: {approved:?}");
    };
    assert_eq!(at_station(&shelf), "specify");
    assert_eq!(shelf.root.revision, revision + 1, "one Act of its own");
    let assembly = shelf.assembly().unwrap();
    let back = (assembly.returns.iter())
        .find(|back| back.key == returned)
        .unwrap();
    assert_eq!((back.deed.act.at, &back.deed.act.actor), (at(32), &ada()));
    assert_eq!(back.deed.channel, Some(Channel::Page));
    assert_eq!(back.to.as_str(), "specify");
    for words in [
        "revised spec diff, which Ada <ada@example.com> approved on the page",
        &format!("criterion `{FITS}` \"It fits the wall.\" (removed)"),
    ] {
        assert!(back.reason.contains(words), "{words}: {}", back.reason);
    }
    let resumed = (assembly.pauses.iter())
        .find(|pause| pause.key == paused)
        .and_then(|pause| pause.resumed.as_ref())
        .unwrap();
    assert_eq!(resumed.deed, back.deed, "it resumes as it goes back");
    assert_eq!(assembly.open_pause(), None);
    assert_eq!(read_back(&shelf), shelf);
}

#[test]
fn a_sub_assembly_whose_part_is_unchanged_resumes_at_its_station() {
    let (mut main, _, mut door) = split();
    let held = sent_back(&mut main);
    let (paused, _) = hold(&mut door, &held, &facts(), false).unwrap();
    let (approval, revised) = approved_again(&mut main);
    let revision = door.root.revision;
    let approved = approve(&mut door, &approval, &revised[&2], &facts(), false).unwrap();
    assert_eq!(approved.resumed, Some(paused));
    assert_eq!(approved.back, None);
    assert_eq!(at_station(&door), "build");
    assert_eq!(door.root.revision, revision + 1);
    let assembly = door.assembly().unwrap();
    let resumed = assembly.pauses[0].resumed.as_ref().unwrap();
    assert_eq!(
        (resumed.deed.act.at, &resumed.deed.act.actor),
        (at(32), &ada())
    );
    assert_eq!(resumed.deed.channel, Some(Channel::Page));
    assert_eq!(assembly.open_pause(), None);
    let unpaused = door.clone();
    let mut again = door.clone();
    let left = approve(&mut again, &approval, &[], &facts(), false).unwrap();
    assert_eq!((left.resumed, left.back), (None, None));
    assert_eq!(again, unpaused, "nothing to lift, nothing recorded");
}

#[test]
fn a_shipped_or_dropped_sub_assembly_is_left_as_it_is() {
    let (mut main, shelf, door) = split();
    let merged = ("4e4e", Some(shelf.root.key));
    record_merged(&mut main, "shelf", merged, (&main_agent(), at(26))).unwrap();
    let left: Vec<u32> = at_work(&main).iter().map(|sub| sub.number).collect();
    assert_eq!(left, [2], "the shelf merged");
    let dropping = json!([{"id": "door", "kind": "task", "stage": "build", "title": "door",
                           "state": "dropped", "reason": "The door waits."}]);
    write(&mut main, &dropping, &context(&main_agent(), 27));
    assert_eq!(at_work(&main), [], "the door's task is dropped");
    let held = sent_back(&mut main);
    let (approval, _) = approved_again(&mut main);
    let mut dropped = door;
    dropped.root.assembly.as_deref_mut().unwrap().dropped = Some(Dropped {
        act: yardlog::Act {
            at: at(28),
            revision: dropped.root.revision + 1,
            actor: Actor::Agent(main_agent()),
        },
        reason: "The door waits.".to_owned(),
        head: None,
    });
    for (log, on_base, ended) in [
        (shelf, true, State::Shipped),
        (dropped, false, State::Dropped),
    ] {
        let mut paused = log.clone();
        let refused = hold(&mut paused, &held, &facts(), on_base);
        assert_eq!(refused, Err(Unheld::Ended(ended)));
        let mut resumed = log.clone();
        let refused = approve(&mut resumed, &approval, &[], &facts(), on_base);
        assert_eq!(refused, Err(Unheld::Ended(ended)));
        assert_eq!((paused, resumed), (log.clone(), log), "left as it is");
    }
}

#[test]
fn the_main_s_spec_diff_approved_again_over_an_intent_written_with_no_split_still_resumes_its_sub_assemblies()
 {
    let (mut main, _, _) = split();
    // The person sends the main back to Intent, which pauses the sub-assemblies at work, which
    // the person cannot resume by hand.
    let since = main.root.revision;
    let asked = Back {
        to: "order".to_owned(),
        reason: REASON.to_owned(),
        at: at(30),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(&mut main, &asked, &facts()).unwrap();
    let held = reached(&main, since, unchanged());
    assert!(matches!(held, Some(Reach::Hold(_))), "{held:?}");
    // The intent is written again with no split and agreed, and the spec diff approved again.
    let reopened = json!([
        {"id": "build", "kind": "stage", "title": "build", "status": "planned"},
        {"id": "order", "kind": "stage", "title": "order", "status": "active"}
    ]);
    write(&mut main, &reopened, &context(&main_agent(), 31));
    let mut intent = super::parts::split_intent();
    intent["split"] = json!([]);
    send(&mut main, &json!([intent]), 31);
    decide(&mut main, "intent", Verdict::Approved, 32, &facts());
    move_to(&mut main, "order", "specify", 33);
    let revised = report(&[(HOLDS, Touch::Changed), (OPENS, Touch::Changed)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[DOOR])];
    send_spec(&mut main, ("again", "spec-2"), &revised, &named, 34).unwrap();
    let since = main.root.revision;
    decide(&mut main, "spec-2", Verdict::Approved, 35, &facts());
    let gate = yardlog::record::line::GateId::parse("spec-approved").unwrap();
    assert_eq!(
        yardlog::assembly::gates::state(&main, &gate),
        yardlog::assembly::gates::GateState::Passed,
        "the main's spec diff passes its gate again"
    );
    // The approval reaches the paused sub-assemblies, which resume by it alone.
    let asked = reached(&main, since, unchanged());
    assert!(
        matches!(asked, Some(Reach::Approved { .. })),
        "the approval asks nothing of the paused sub-assemblies: {asked:?}"
    );
}
