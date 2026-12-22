//! A main Assembly's returns reaching its sub-assemblies (the Feature "Accept a sub-assembly's
//! part in its main"), after the main's own write. The person's return of the main to Order or
//! Specify, by `loft yard assembly back`, the page's return or a rejection that names one of them,
//! pauses each sub-assembly at work, the return its cause; the person's approval of the main's
//! revised spec diff, in the terminal or on the page, resumes each, and sends back to Specify each
//! whose part the revised spec diff changed: a node of it that entered or left the part, that the
//! two spec diffs touch otherwise, or whose own content differs in the main's `spec/` between the
//! two pinned commits, read through git. What the main asks is read under the main's lock from
//! its Yard Log as the write leaves it; each sub-assembly's Yard Log, the one the worktree on its
//! branch holds, takes it in a write of its own once the main's write stands. A sub-assembly no
//! worktree holds is left out, and the result says what each sub-assembly took, or why it was not
//! reached.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::parts::{Contents, Pinned, Revised};
use yardlog::assembly::reach::{self, AtWork, Reach};
use yardlog::write::reached::{self as taken, Approved};
use yardlog::{Actor, Time, YardLog};
use yardlog_store::Held;
use yardlog_store::git::YardGit;

use crate::yard::branch::{Branch, Unapplied};
use crate::yard::page::views::part;

/// What a write of a main Assembly's Yard Log asks of its sub-assemblies at work.
pub struct Reaching {
    reach: Reach,
    subs: Vec<AtWork>,
}

impl Reaching {
    /// What the write that brought the main Assembly's Yard Log `log` on from the revision `since`
    /// asks, where it asks anything of a sub-assembly at work. Where the main's spec diff passed
    /// again, each part's nodes are compared by their content too, in the main's `spec/` at the
    /// two pinned commits, as the repository under the main's worktree `tree` holds them.
    pub fn of(log: &YardLog, since: u64, tree: &Path) -> Option<Self> {
        let subs = reach::at_work(log);
        if subs.is_empty() {
            return None;
        }
        let reach = reach::reached(log, since, |pinned| contents(tree, pinned))?;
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
            let took = sub_branch(branch, sub)
                .map_or_else(|why| unreached(&why), |there| self.taken(&there, sub));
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
        let applied = there.update(|current| {
            let gone = || unreached("its worktree holds its Yard Log no longer");
            let mut log = current.ok_or_else(|| Unapplied::Refused(gone()))?;
            let facts = there.facts(Some(&log), None).map_err(Unapplied::Failed)?;
            let took = match &self.reach {
                Reach::Hold(held) => taken::hold(&mut log, held, &facts, on_base)
                    .map(|(pause, _)| json!({ "outcome": "paused", "pause": pause.to_string() })),
                Reach::Approved { approval, revised } => {
                    let changed = (revised.parts.get(&sub.number)).map_or(&[][..], Vec::as_slice);
                    let uncompared = revised.uncompared.as_deref();
                    taken::approve(&mut log, approval, changed, &facts, on_base)
                        .map(|approved| resumed(&approved, changed, uncompared))
                }
            };
            let mut took = took.map_err(|unheld| {
                Unapplied::Refused(json!({ "outcome": "ended", "why": unheld.to_string() }))
            })?;
            took["revision"] = json!(log.root.revision);
            Ok((log, took))
        });
        match applied {
            Ok(Ok(took) | Err(took)) => took,
            Err(failure) => unreached(&failure.said()),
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
/// between the main's `spec/` at the commit its spec diff approved before was pinned at and at the
/// commit of the one approved last, as the repository under `tree` holds them; or why they were
/// compared by the two spec diffs' reports alone.
fn contents(tree: &Path, pinned: &Pinned<'_>) -> Contents {
    const BY_REPORTS: &str =
        "so each part's nodes were compared by the two spec diffs' reports alone";
    let ((Some(then), then_root), (Some(now), now_root)) = (pinned.before, pinned.last) else {
        return Err(format!(
            "an approved spec diff of the main was pinned at no commit, {BY_REPORTS}"
        ));
    };
    if then == now {
        return if then_root == now_root {
            Ok(BTreeSet::new())
        } else {
            Err(format!(
                "both approved spec diffs of the main were pinned at the commit {now}, which holds \
                 at most one of them, {BY_REPORTS}"
            ))
        };
    }
    part::changed_between(tree, (then, now), &pinned.keys)
        .map_err(|why| format!("{why}, {BY_REPORTS}"))
}

/// The branch of the sub-assembly `sub`, beside the main's branch `branch`, whose Yard Log the
/// worktree on its branch holds; or why there is none.
fn sub_branch(branch: &Branch, sub: &AtWork) -> Result<Branch, String> {
    let (on, key) = (&sub.started.branch, sub.started.key);
    let place = match branch.store.log_on(&branch.git, on) {
        Ok(Some((place, Held::Log(log)))) if log.root.key == key => place,
        Ok(Some((_, Held::Log(log)))) => {
            return Err(format!(
                "the worktree on `{on}` holds the Yard Log {}, and not the sub-assembly's, {key}",
                log.root.key
            ));
        }
        Ok(Some((_, Held::Newer(format)))) => {
            return Err(format!(
                "Yard Log of `{on}` is `{format}`, newer than this `loft` reads"
            ));
        }
        Ok(Some((_, Held::Absent)) | None) => {
            return Err(format!(
                "no worktree on `{on}` holds the sub-assembly's Yard Log, {key}"
            ));
        }
        Err(error) => return Err(format!("Yard Log of `{on}` cannot be read: {error}")),
    };
    Branch::at(YardGit::default(), place, branch.beyond.clone()).map_err(|failure| failure.said())
}
