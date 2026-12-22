//! A main Assembly's return and its spec diff approved again, as each of its sub-assemblies at work
//! takes them (the Feature "Accept a sub-assembly's part in its main"; `assembly::reach` says what
//! the main asks). The main's return to Order or Specify pauses the sub-assembly, the return its
//! cause: the pause names the main's Yard Log, the return and its reason, with the Act of the
//! person who sent the main back. Once the person approves the main's revised spec diff, Yard
//! Client resumes it: at its station where its part is unchanged; where its part changed and it
//! stands beyond Specify, as it goes back to Specify, the return naming the nodes that changed and
//! giving the main's approval as its reason, by the person who gave it, in one Act. A sub-assembly
//! that shipped, was dropped or whose Yard Log is closed takes neither.

use super::Facts;
use super::back::{Back, Unreturned, back_by_yard};
use super::pause::{Unheld, assembly_mut, holdable, lift, open_pause};
use crate::actor::act::Actor;
use crate::assembly::parts::Revised;
use crate::assembly::reach::{MainApproval, MainHold};
use crate::log::YardLog;
use crate::record::assembly::{Cause, Deed, Pause, Resume};
use crate::record::keys::{PauseKey, ReturnKey};
use crate::record::line::{SPECIFY, StationId};

/// Pauses the sub-assembly whose Yard Log is `log` by its main's return `held`, at the branch's
/// head `facts` gives; `on_base` says whether its base branch holds its Yard Log. Gives the
/// pause's key, and whether this recorded it, which it does not where a pause by a main's return
/// is open already.
///
/// # Errors
///
/// Yard Log is closed or plain, or the sub-assembly has ended.
pub fn hold(
    log: &mut YardLog,
    held: &MainHold,
    facts: &Facts,
    on_base: bool,
) -> Result<(PauseKey, bool), Unheld> {
    holdable(log, on_base)?;
    if let Some(open) = open_pause(log, Cause::Main) {
        return Ok((open, false));
    }
    let act = super::act(log, held.at, held.actor.clone());
    let key = PauseKey::mint();
    let pause = Pause {
        key,
        cause: Cause::Main,
        deed: Deed {
            act,
            channel: held.channel,
            recorder: held.recorder.clone(),
        },
        since: None,
        reason: Some(held.reason.clone()).filter(|reason| !reason.trim().is_empty()),
        head: facts.head.clone(),
        by_main: Some(held.by),
        resumed: None,
    };
    assembly_mut(log).pauses.push(pause);
    Ok((key, true))
}

/// What a sub-assembly took of its main's spec diff approved again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved {
    /// The pause by the main's return that it lifted, where one was open.
    pub resumed: Option<PauseKey>,
    /// Its return to Specify, where its part changed and it stood beyond Specify; or why the
    /// return was refused, which leaves it at its station.
    pub back: Option<Result<ReturnKey, Unreturned>>,
}

/// Resumes the sub-assembly whose Yard Log is `log` by the person's approval `approval` of its
/// main's revised spec diff, which changed the nodes `changed` of its part, with what `facts`
/// gives; `on_base` says whether its base branch holds its Yard Log. Where `changed` names a node
/// and the sub-assembly stands beyond Specify, it goes back to Specify, and the pause by the
/// main's return, where one is open, is lifted with that return's Act; else it stays at its
/// station, and the pause is lifted by an Act of its own.
///
/// # Errors
///
/// Yard Log is closed or plain, or the sub-assembly has ended.
pub fn approve(
    log: &mut YardLog,
    approval: &MainApproval,
    changed: &[Revised],
    facts: &Facts,
    on_base: bool,
) -> Result<Approved, Unheld> {
    holdable(log, on_base)?;
    let open = open_pause(log, Cause::Main);
    let back = (!changed.is_empty() && beyond_specify(log)).then(|| {
        let back = Back {
            to: SPECIFY.to_owned(),
            reason: reason(approval, changed),
            at: approval.at,
            person: approval.person.clone(),
            channel: approval.channel,
            recorder: None,
        };
        back_by_yard(log, &back, facts).map(|(key, _)| key)
    });
    if let Some(key) = open {
        let returned = (back.as_ref().and_then(|back| back.as_ref().ok()))
            .and_then(|key| log.assembly()?.returns.iter().find(|back| back.key == *key))
            .map(|back| back.deed.clone());
        let deed = returned.unwrap_or_else(|| {
            let (name, email) = approval.person.clone();
            Deed {
                act: super::act(log, approval.at, Actor::Person { name, email }),
                channel: Some(approval.channel),
                recorder: None,
            }
        });
        let model = facts.model.clone();
        lift(log, key, Resume { deed, model });
    }
    Ok(Approved {
        resumed: open,
        back,
    })
}

/// Whether the Assembly whose Yard Log is `log` stands at a station after Specify.
fn beyond_specify(log: &YardLog) -> bool {
    let Some(assembly) = log.assembly() else {
        return false;
    };
    let specify = StationId::parse(SPECIFY).expect("a station's id");
    let place = |station: &StationId| assembly.line.station(station).map(|(at, _)| at);
    match (assembly.current(), place(&specify)) {
        (Some(current), Some(specify)) => place(&current.station).is_some_and(|at| at > specify),
        _ => false,
    }
}

/// The reason of a sub-assembly's return to Specify: the main's approval of its revised spec
/// diff, by the person who gave it and where, and each node of the part it changed.
fn reason(approval: &MainApproval, changed: &[Revised]) -> String {
    let (name, email) = &approval.person;
    let nodes: Vec<String> = (changed.iter())
        .map(|node| {
            let how = node.touch.map_or("left the part", |touch| touch.as_str());
            format!("{} `{}` \"{}\" ({how})", node.kind, node.key, node.name)
        })
        .collect();
    format!(
        "The main Assembly's revised spec diff, which {name} <{email}> approved on the {}, \
         changed this sub-assembly's part: {}. Take the part again at Specify.",
        approval.channel.as_str(),
        nodes.join("; ")
    )
}
