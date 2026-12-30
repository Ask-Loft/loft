//! What a write of a main Assembly's Yard Log asks of its sub-assemblies at work (the Feature
//! "Accept a sub-assembly's part in its main"). The person's return of the main to Order or
//! Specify pauses each of them, with the return as its cause. The main's spec diff approved again
//! after such a return resumes each, and sends back to Specify each whose part the revised spec
//! diff changed, naming the nodes that changed. A sub-assembly at work is one the main's task for
//! it names as started, whose task is neither dropped nor done by its merge. This module reads it
//! all from the main's Yard Log; the caller finds each sub-assembly's Yard Log and writes it there
//! (`write::reached`), each in a write of its own.

use std::collections::BTreeSet;

use crate::actor::act::{Actor, Agent, Channel, Time};
use crate::assembly::gates;
use crate::assembly::parts::{self, Contents, Pinned, Revisions};
use crate::log::{YardLog, order};
use crate::record::assembly::MainReturn;
use crate::record::body::{Body, SubAssembly, SubAssemblyLog, TaskState};
use crate::record::keys::{ResponseKey, YardLogKey};
use crate::record::line::{GateId, SPEC_APPROVED};

/// A sub-assembly at work, as its main's task for it names it: its number in the split and where
/// it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtWork {
    pub number: u32,
    pub started: SubAssemblyLog,
}

/// The main's return to Order or Specify, as each of its sub-assemblies at work records its pause
/// by it: the main's Yard Log and the return, when it was made and by whom, on which channel and
/// with the agent that recorded it for the person where one did, and its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHold {
    pub by: MainReturn,
    pub at: Time,
    pub actor: Actor,
    pub channel: Option<Channel>,
    pub recorder: Option<Agent>,
    pub reason: String,
}

/// The person's approval of the main's revised spec diff, which passed its gate spec approved
/// again, as each of its sub-assemblies at work records its resume and, where its part changed,
/// its return to Specify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainApproval {
    pub main: YardLogKey,
    pub approval: ResponseKey,
    pub at: Time,
    /// The person, by name and email.
    pub person: (String, String),
    pub channel: Channel,
}

/// What a write of a main Assembly's Yard Log asks of its sub-assemblies at work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// The person sent the main back to Intent or Specify: each pauses, with the return as its
    /// cause.
    Hold(MainHold),
    /// The main's gate spec approved passed again: each resumes, and each whose part the revised
    /// spec diff changed, by the nodes `revised` gives for its number, goes back to Specify.
    Approved {
        approval: MainApproval,
        revised: Revisions,
    },
}

/// What the write that brought the main Assembly's Yard Log `main` on from the revision `since`
/// asks of its sub-assemblies at work: a return it made to Order or Specify, or the gate spec
/// approved it passed again once a spec diff was approved before, its parts compared as
/// `parts::revised` compares them, with the content of their nodes as `contents` finds it, and no
/// part changed where they cannot be compared. None for any other write, and for a Yard Log that
/// is no main Assembly's.
pub fn reached(
    main: &YardLog,
    since: u64,
    contents: impl FnOnce(&Pinned<'_>) -> Contents,
) -> Option<Reach> {
    let assembly = main.assembly().filter(|_| !main.is_sub_assembly())?;
    let gate = GateId::parse(SPEC_APPROVED).expect("a gate's id");
    assembly.line.station_of_gate(&gate)?;
    let back = (assembly.returns.iter())
        .filter(|back| back.deed.act.revision > since)
        .filter(|back| gates::unpasses(&assembly.line, &back.to, &gate))
        .max_by_key(|back| order(&back.deed.act, back.key.key()));
    if let Some(back) = back {
        return Some(Reach::Hold(MainHold {
            by: MainReturn {
                main: main.root.key,
                back: back.key,
            },
            at: back.deed.act.at,
            actor: back.deed.act.actor.clone(),
            channel: back.deed.channel,
            recorder: back.deed.recorder.clone(),
            reason: back.reason.clone(),
        }));
    }
    let pins = gates::pins(main);
    if pins.len() < 2 || !pins.iter().any(|pin| pin.act.revision > since) {
        return None;
    }
    // The gate passed again resumes each sub-assembly its return paused, whether or not the parts
    // can be compared: where neither spec diff answers an intent with a split, no sub-assembly had
    // a part to change, so none is sent back.
    let revised = parts::revised(main, contents).unwrap_or_default();
    let (_, response) = gates::passing(main, &gate)?;
    let Actor::Person { name, email } = &response.act.actor else {
        return None;
    };
    let approval = MainApproval {
        main: main.root.key,
        approval: response.key,
        at: response.act.at,
        person: (name.clone(), email.clone()),
        channel: response.channel,
    };
    Some(Reach::Approved { approval, revised })
}

/// Each sub-assembly at work of the main Assembly whose Yard Log is `main`, in the order of its
/// tasks: each neither shipped nor dropped that has started.
#[must_use]
pub fn at_work(main: &YardLog) -> Vec<AtWork> {
    unshipped(main)
        .into_iter()
        .filter_map(|sub| {
            Some(AtWork {
                number: sub.number,
                started: sub.started.clone()?,
            })
        })
        .collect()
}

/// Whether the main Assembly whose Yard Log is `main` awaits a part of the split its approved spec
/// diff gives (the Feature "Follow the base"): whether a sub-assembly of it, neither shipped nor
/// dropped, has not passed its gate spec approved, either not started or started where `passed`
/// does not find the gate passed in its Yard Log, which the caller reads. A rebase onto a move
/// that changes a node otherwise than the main's approved spec diff has it would leave that
/// sub-assembly's part on no commit of the main's branch. False for a sub-assembly, and for a main
/// whose split no approved spec diff gives.
#[must_use]
pub fn awaits_a_part(main: &YardLog, passed: impl Fn(&SubAssemblyLog) -> bool) -> bool {
    !main.is_sub_assembly()
        && parts::approved(main, &BTreeSet::new()).is_some()
        && (unshipped(main).into_iter())
            .any(|sub| (sub.started.as_ref()).is_none_or(|started| !passed(started)))
}

/// Each sub-assembly of the split of the main Assembly whose Yard Log is `main` that is neither
/// shipped nor dropped, as the main records it, in the order of its tasks: each a task of it names,
/// started or not, but one whose task is dropped or done (a sub-assembly's drop drops its main's
/// task), or whose merge the main records among its base's moves.
fn unshipped(main: &YardLog) -> Vec<&SubAssembly> {
    let merged: Vec<YardLogKey> = (main.assembly().into_iter())
        .flat_map(|assembly| &assembly.moves)
        .filter_map(|moved| moved.sub.key)
        .collect();
    (main.blocks())
        .filter_map(|block| match &block.current().body {
            Body::Task(task) if !matches!(task.state, TaskState::Dropped | TaskState::Done) => {
                task.sub_assembly.as_ref()
            }
            _ => None,
        })
        .filter(|sub| (sub.started.as_ref()).is_none_or(|started| !merged.contains(&started.key)))
        .collect()
}
