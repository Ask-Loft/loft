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
//! reached. Each side is told what the other did (the Feature "Tell each side of a split what the
//! other did"): the last session of each sub-assembly paused or resumed is kept a notice of it, and
//! where the agent of a sub-assembly recorded the main's return, or the person's answer to a gap a
//! sub-assembly raised started it (the Feature "Raise a spec gap in the main"), so is the main's
//! last session.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use yardlog::assembly::parts::{Contents, Pinned, Revised};
use yardlog::assembly::sub_assemblies::reach::{self, AtWork, Reach};
use yardlog::assembly::{gates, titles};
use yardlog::record::body::Body;
use yardlog::record::line::{GateId, SPEC_APPROVED};
use yardlog::write::reached::{self as taken, Approved};
use yardlog::write::split;
use yardlog::{Actor, Agent, Time, YardLog, YardLogKey};
use yardlog_store::home::Home;

use crate::tree::compare::part;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::caller::notices::{self, Told};
use crate::yard::session::guard::{pinned, state_root_at};
use crate::yard::working_tree::last;

/// What a write of a main Assembly's Yard Log asks of its sub-assemblies at work.
pub struct Reaching {
    reach: Reach,
    subs: Vec<AtWork>,
    main: Named,
}

/// The main Assembly as its notices name it: its name, key and branch, each sub-assembly at work
/// by the name the split gives it, the station its return sent it back to, each gap whose answer
/// started that return, and the approval that passed its gate spec approved again, by its block's
/// id.
struct Named {
    name: String,
    key: YardLogKey,
    branch: String,
    subs: BTreeMap<u32, String>,
    to: String,
    gaps: Vec<String>,
    approval: String,
}

impl Named {
    /// The main whose Yard Log is `log`, on the branch `branch`, as `reach` asks of its
    /// sub-assemblies `subs`.
    fn of(log: &YardLog, branch: &str, (reach, subs): (&Reach, &[AtWork])) -> Self {
        let assembly = log.assembly();
        let back = match reach {
            Reach::Hold(held) => assembly.and_then(|assembly| {
                (assembly.returns.iter()).find(|back| back.key == held.by.back)
            }),
            Reach::Approved { .. } => None,
        };
        let to = assembly.zip(back).and_then(|(assembly, back)| {
            let (_, station) = assembly.line.station(&back.to)?;
            Some(titles::of_station(station).to_owned())
        });
        let gaps = (back.into_iter().flat_map(|back| &back.gaps))
            .filter_map(|key| {
                let (_, block) = log.block(*key)?;
                let Body::Question(question) = &block.current().body else {
                    return None;
                };
                let gap = question.gap.as_ref()?;
                Some(format!(
                    "`{}` that its sub-assembly {} (\"{}\") raised: \"{}\"",
                    block.id, gap.sub.number, gap.sub.name, question.prompt
                ))
            })
            .collect();
        let approval = GateId::parse(SPEC_APPROVED)
            .ok()
            .and_then(|gate| gates::passing(log, &gate).map(|(block, _)| block.id.to_string()));
        let named = |sub: &AtWork| split::named_sub(log, sub.number, Some(&sub.started)).name;
        Self {
            name: assembly
                .map(|assembly| assembly.name.clone())
                .unwrap_or_default(),
            key: log.root.key,
            branch: branch.to_owned(),
            subs: subs.iter().map(|sub| (sub.number, named(sub))).collect(),
            to: to.unwrap_or_default(),
            gaps,
            approval: approval.unwrap_or_default(),
        }
    }

    /// The main, as a notice that tells of it names it.
    fn told(&self) -> Told<'_> {
        Told {
            name: &self.name,
            key: self.key,
            branch: &self.branch,
        }
    }

    /// The sub-assembly `sub`, as a notice that tells of it names it.
    fn told_of<'a>(&'a self, sub: &'a AtWork) -> Told<'a> {
        Told {
            name: self.subs.get(&sub.number).map_or("", String::as_str),
            key: sub.started.key,
            branch: &sub.started.branch,
        }
    }

    /// The sub-assembly `number`, as a notice of the main names it.
    fn sub(&self, number: u32) -> String {
        let name = self.subs.get(&number).map_or("", String::as_str);
        format!("its sub-assembly {number} (\"{name}\")")
    }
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
        let main = Named::of(log, branch.store.branch(), (&reach, &subs));
        Some(Self { reach, subs, main })
    }

    /// Carries it out from the main's branch `branch`, once the main's write stands: what each
    /// sub-assembly took, as the result gives it under `subAssemblies`. The last session of each
    /// is told what it took, and where the person's answer to a gap, or the agent of a
    /// sub-assembly, sent the main back, the main's last session is told of it.
    pub fn carry_out(&self, branch: &Branch) -> Value {
        let (mut reached, mut returned_by) = (Vec::new(), None);
        for sub in &self.subs {
            let (given, returned) = self.reached(branch, sub);
            if returned {
                returned_by = Some(sub.number);
            }
            reached.push(given);
        }
        if let Reach::Hold(held) = &self.reach {
            let by = match (self.main.gaps.as_slice(), returned_by) {
                ([gap], _) => Some(format!("the person's answer to the gap {gap}")),
                ([], Some(number)) => Some(format!(
                    "the agent of {}{}",
                    self.main.sub(number),
                    for_reason(&held.reason)
                )),
                ([], None) => None,
                (gaps, _) => Some(format!(
                    "the person's answers to the gaps {}",
                    gaps.join("; ")
                )),
            };
            if let Some(by) = by {
                let text = format!(
                    "It was sent back to {} by {by}. Its sub-assemblies at work are paused until \
                     its spec diff is approved again.",
                    self.main.to
                );
                let told = (&self.main.told(), text.as_str());
                last::tell(branch.tree(), told, self.recorder(), held.at);
            }
        }
        Value::Array(reached)
    }

    /// What the sub-assembly `sub`, beside the main's branch `branch`, took, as the result gives
    /// it, its last session told of it; and whether that session's agent recorded the main's
    /// return.
    fn reached(&self, branch: &Branch, sub: &AtWork) -> (Value, bool) {
        let mut given = json!({
            "key": sub.started.key.to_string(),
            "branch": sub.started.branch,
            "number": sub.number,
        });
        let (took, returned) = match branch.sub_assembly(&sub.started, None) {
            Ok((there, _)) => {
                let took = self.taken(&there, sub);
                let returned = self.tell(&there, sub, &took);
                (took, returned)
            }
            Err(why) => (unreached(&why), false),
        };
        if let (Some(given), Value::Object(took)) = (given.as_object_mut(), took) {
            given.extend(took);
        }
        (given, returned)
    }

    /// The agent that recorded the main's return for the person, where one did.
    fn recorder(&self) -> Option<&Agent> {
        match &self.reach {
            Reach::Hold(held) => held.recorder.as_ref(),
            Reach::Approved { .. } => None,
        }
    }

    /// Keeps for the last session of the sub-assembly `sub`, whose Yard Log the branch `there`
    /// holds, the notice of what it `took`, where it was paused or resumed; whether that session's
    /// agent recorded the main's return, which keeps it none.
    fn tell(&self, there: &Branch, sub: &AtWork, took: &Value) -> bool {
        let Some(home) = Home::from_env() else {
            return false;
        };
        let Ok(Some(session)) = last::session(&home, there.tree()) else {
            return false;
        };
        if (self.recorder()).is_some_and(|agent| last::is_of(&home, agent, &session)) {
            return true;
        }
        if let Some(text) = self.notice(took) {
            let (at, _) = self.made();
            let _ = notices::keep(&home, &session, (&self.main.told_of(sub), &text), at);
        }
        false
    }

    /// What the last session of a sub-assembly is told of what it `took`: that the main's return
    /// paused it, or that the main's approval resumed it, at its station or back at Specify; none
    /// where it took neither.
    fn notice(&self, took: &Value) -> Option<String> {
        let main = format!(
            "its main Assembly \"{}\", on `{}`,",
            self.main.name, self.main.branch
        );
        match &self.reach {
            Reach::Hold(held) if took["outcome"] == "paused" => Some(format!(
                "{} was sent back to {}{}. It is paused until the main's spec diff is approved \
                 again: do nothing on it while it is paused.",
                capitalized(&main),
                self.main.to,
                for_reason(&held.reason)
            )),
            Reach::Approved { approval, .. } if took.get("resumed").is_some() => {
                let (person, _) = &approval.person;
                let approved = format!(
                    "{person} approved the spec diff of {main} again, by its approval `{}`.",
                    self.main.approval
                );
                let nodes = changed(&took["changed"]);
                let write = "Write its new part onto its tree with `loft yard assembly part`.";
                let then = match took["outcome"].as_str() {
                    Some("sent-back") => {
                        format!("It went back to Specify, since its part changed: {nodes}. {write}")
                    }
                    _ if !nodes.is_empty() => {
                        format!("It stays at its station, and its part changed: {nodes}. {write}")
                    }
                    _ => "It resumes at its station.".to_owned(),
                };
                Some(format!("{approved} {then}"))
            }
            _ => None,
        }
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

/// The words that give a return's `reason`, where it has one.
fn for_reason(reason: &str) -> String {
    if reason.trim().is_empty() {
        String::new()
    } else {
        format!(", for the person's reason: \"{reason}\"")
    }
}

/// `text` with its first letter made upper case.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The nodes of a part that `changed`, as a resume gives them, in words.
fn changed(changed: &Value) -> String {
    let nodes = changed.as_array().into_iter().flatten().map(|node| {
        let how = match node["change"].as_str() {
            Some("left") => "left the part",
            Some(how) => how,
            None => "changed",
        };
        format!(
            "the {} `{}` (\"{}\"), {how}",
            node["kind"].as_str().unwrap_or("node"),
            node["key"].as_str().unwrap_or_default(),
            node["name"].as_str().unwrap_or_default()
        )
    });
    nodes.collect::<Vec<_>>().join("; ")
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
