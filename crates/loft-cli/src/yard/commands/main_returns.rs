//! A main Assembly's returns reaching its sub-assemblies (the Feature "Accept a sub-assembly's
//! part in its main"), after the main's own write. The person's return of the main to Intent or
//! Specify, by `loft yard assembly back`, the page's return or a rejection that names one of them,
//! pauses each sub-assembly at work, the return its cause; the person's approval of the main's
//! revised spec diff, in the terminal or on the page, resumes each, and sends back to Specify each
//! whose part the revised spec diff changed: a node of it that entered or left the part, that the
//! two spec diffs touch otherwise, or whose own content differs in the main's `spec/` between the
//! commits of the main's branch that hold the two pinned state roots, read through git. What the
//! main asks is read under the main's lock from
//! its Yard Log as the write leaves it; each sub-assembly's Yard Log, the one the worktree on its
//! branch holds, takes it in a write of its own once the main's write stands. A sub-assembly no
//! worktree holds is left out, and the result says what each sub-assembly took, or why it was not
//! reached.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::parts::{Contents, Pinned, Revised};
use yardlog::assembly::reach::{self, AtWork, Reach};
use yardlog::write::reached::{self as taken, Approved};
use yardlog::{Actor, Time, YardLog};

use crate::tree::compare::part;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::commands::read::pinned;
use crate::yard::session::guard::state_root_at;

/// What a write of a main Assembly's Yard Log asks of its sub-assemblies at work.
pub struct Reaching {
    reach: Reach,
    subs: Vec<AtWork>,
}

impl Reaching {
    /// What the write that brought the main Assembly's Yard Log `log` on from the revision `since`
    /// asks, where it asks anything of a sub-assembly at work. Where the main's spec diff passed
    /// again, each part's nodes are compared by their content too, in the main's `spec/` at the
    /// commits of the main's branch `branch` that hold the two pinned state roots.
    pub fn of(log: &YardLog, since: u64, branch: &Branch) -> Option<Self> {
        let subs = reach::at_work(log);
        if subs.is_empty() {
            return None;
        }
        let reach = reach::reached(log, since, |pinned| {
            contents((branch, &log.root.base), pinned)
        })?;
        Some(Self { reach, subs })
    }

    /// Carries it out from the main's branch `branch`, once the main's write stands: what each
    /// sub-assembly took, as the result gives it under `subAssemblies`.
    pub fn carry_out(&self, branch: &Branch) -> Value {
        let reached = self.subs.iter().map(|sub| {
            let mut given = json!({
                "key": sub.started.key.to_string(),
                "branch": sub.started.branch,
                "number": sub.number,
            });
            let took = (branch.sub_assembly(&sub.started, None))
                .map_or_else(|why| unreached(&why), |(there, _)| self.taken(&there, sub));
            if let (Some(given), Value::Object(took)) = (given.as_object_mut(), took) {
                given.extend(took);
            }
            given
        });
        Value::Array(reached.collect())
    }

    /// When the main's write was made, and by whom, as each sub-assembly records it.
    fn made(&self) -> (Time, Actor) {
        match &self.reach {
            Reach::Hold(held) => (held.at, held.actor.clone()),
            Reach::Approved { approval, .. } => {
                let (name, email) = approval.person.clone();
                (approval.at, Actor::Person { name, email })
            }
        }
    }

    /// What the sub-assembly `sub`, whose Yard Log the branch `there` holds, took, in a write of
    /// its own.
    fn taken(&self, there: &Branch, sub: &AtWork) -> Value {
        let (at, actor) = self.made();
        let opened = match there.open(at, || Ok(actor)) {
            Ok(opened) => opened,
            Err(failure) => return unreached(&failure.said()),
        };
        // A sub-assembly whose base branch holds its Yard Log has shipped, and takes nothing.
        let on_base = match there.merged(&opened) {
            Ok(on_base) => on_base,
            Err(failure) => return unreached(&failure.said()),
        };
        let applied = there.write_beside("its worktree holds its Yard Log no longer", |log| {
            let facts = there.facts(Some(log), None).map_err(Unapplied::Failed)?;
            let took = match &self.reach {
                Reach::Hold(held) => taken::hold(log, held, &facts, on_base)
                    .map(|(pause, _)| json!({ "outcome": "paused", "pause": pause.to_string() })),
                Reach::Approved { approval, revised } => {
                    let changed = (revised.parts.get(&sub.number)).map_or(&[][..], Vec::as_slice);
                    let uncompared = revised.uncompared.as_deref();
                    taken::approve(log, approval, changed, &facts, on_base)
                        .map(|approved| resumed(&approved, changed, uncompared))
                }
            };
            let mut took = took.map_err(|unheld| {
                Unapplied::Refused(json!({ "outcome": "ended", "why": unheld.to_string() }))
            })?;
            took["revision"] = json!(log.root.revision);
            Ok(took)
        });
        match applied {
            Ok(Ok(took) | Err(took)) => took,
            Err(why) => unreached(&why),
        }
    }
}

/// What a sub-assembly that took the main's spec diff approved again gives: sent back to Specify
/// where its part `changed` and it stood beyond Specify, else at its station, with the pause it
/// lifted, and why its part was compared by the reports alone where it was.
fn resumed(approved: &Approved, changed: &[Revised], uncompared: Option<&str>) -> Value {
    let mut took = match &approved.back {
        Some(Ok(back)) => json!({ "outcome": "sent-back", "return": back.to_string() }),
        Some(Err(why)) => json!({ "outcome": "stays", "why": why.to_string() }),
        None => json!({ "outcome": "stays" }),
    };
    if let Some(pause) = approved.resumed {
        took["resumed"] = json!(pause.to_string());
    }
    if let Some(why) = uncompared {
        took["uncompared"] = json!(why);
    }
    if !changed.is_empty() {
        let nodes = changed.iter().map(|node| {
            let change = node.touch.map_or("left", |touch| touch.as_str());
            json!({ "key": node.key.to_string(), "kind": node.kind, "name": node.name,
                    "change": change })
        });
        took["changed"] = Value::Array(nodes.collect());
    }
    took
}

/// What a sub-assembly not reached gives, saying why.
fn unreached(why: &str) -> Value {
    json!({ "outcome": "unreached", "why": why })
}

/// The nodes of the sub-assemblies' parts, among those `pinned` names, whose own content differs
/// between the main's `spec/` at the commit of the main's branch `branch`, whose base is `base`,
/// that holds the state root of its spec diff approved before, and at the one that holds the state
/// root of the spec diff approved last; or why they were compared by the two spec diffs' reports
/// alone. The spec diff approved last is read from the main's worktree where no commit holds its
/// state root yet, or git cannot say, and the worktree's does, as before the main commits the
/// `spec/` the person approved.
fn contents((branch, base): (&Branch, &str), pinned: &Pinned<'_>) -> Contents {
    const BY_REPORTS: &str =
        "so each part's nodes were compared by the two spec diffs' reports alone";
    if pinned.before == pinned.last {
        return Ok(BTreeSet::new());
    }
    let unheld = |which: &str, root: &str| {
        format!(
            "no commit of the main's branch holds the state root {root} of its spec diff approved \
             {which}, {BY_REPORTS}"
        )
    };
    let unsearched = |why: String| format!("{why}, {BY_REPORTS}");
    let holding = pinned::Holding::of(branch, base).map_err(unsearched)?;
    let then = match holding.find(pinned.before) {
        Ok(Some(then)) => then,
        Ok(None) => return Err(unheld("before", pinned.before)),
        Err(why) => return Err(unsearched(why)),
    };
    let now = match holding.find(pinned.last) {
        Ok(Some(now)) => Some(now),
        _ if state_root_at(branch.tree()).as_deref() == Some(pinned.last) => None,
        Ok(None) => return Err(unheld("last", pinned.last)),
        Err(why) => return Err(unsearched(why)),
    };
    part::changed_between(branch.tree(), (&then, now.as_deref()), &pinned.keys)
        .map_err(|why| format!("{why}, {BY_REPORTS}"))
}
