//! A main Assembly whose intent is agreed again with no split once the person sent it back: its
//! spec diff approved again gives no sub-assembly a part, so each sub-assembly at work lost the
//! whole part it took, and what the approval asks of it says so.

use serde_json::json;
use yardlog::Channel;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::sub_assemblies::reach::{Reach, reached};
use yardlog::record::body::Verdict;
use yardlog::write::back::{Back, back};

use super::main_returns::{REASON, split, unchanged};
use super::parts::{DOOR, HOLDS, OPENS, SHELF, report, send_spec, split_intent};
use crate::assembly::{decide, facts, move_to, send, write};
use crate::common::{at, context, main_agent};

#[test]
fn the_main_s_spec_diff_approved_again_over_an_intent_with_no_split_names_each_sub_assembly_s_part_as_left()
 {
    let (mut main, _, _) = split();
    let asked = Back {
        to: "order".to_owned(),
        reason: REASON.to_owned(),
        at: at(30),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(&mut main, &asked, &facts()).unwrap();
    let reopened = json!([
        {"id": "build", "kind": "stage", "title": "build", "status": "planned"},
        {"id": "order", "kind": "stage", "title": "order", "status": "active"}
    ]);
    write(&mut main, &reopened, &context(&main_agent(), 31));
    let mut intent = split_intent();
    intent["split"] = json!([]);
    send(&mut main, &json!([intent]), 31);
    decide(&mut main, "intent", Verdict::Approved, 32, &facts());
    move_to(&mut main, "order", "specify", 33);
    let revised = report(&[(HOLDS, Touch::Changed), (OPENS, Touch::Changed)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[DOOR])];
    send_spec(&mut main, ("again", "spec-2"), &revised, &named, 34).unwrap();
    let since = main.root.revision;
    decide(&mut main, "spec-2", Verdict::Approved, 35, &facts());
    let Some(Reach::Approved { revised, .. }) = reached(&main, since, unchanged()) else {
        panic!("the approval asks nothing of the paused sub-assemblies");
    };
    // With no split, no sub-assembly has a part: each lost every node of the part it took.
    for number in [1, 2] {
        let nodes = revised.parts.get(&number).map_or(&[][..], Vec::as_slice);
        assert!(
            !nodes.is_empty() && nodes.iter().all(|node| node.touch.is_none()),
            "the sub-assembly {number} reads as unchanged, though it has no part now: {revised:?}"
        );
    }
}
