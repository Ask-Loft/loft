//! The end of a main agent's turn in `spec` (the Feature "Guard each mode"), kept going once while
//! the specification has not reached the person. A sub-assembly sends no approval of its own: its
//! gate spec approved passes by the person's approval of the main's spec diff once a `spec-change`
//! view holds its part. So its turn ends once that gate has passed, once the agent has sent the
//! person a submission since its latest view, or once the main was sent back since that view; until
//! then the steps name the view to record, or each node the view found differing from the part and
//! the main's Specify, and never an approval.

use crate::actor::act::{Act, Time};
use crate::assembly::gates;
use crate::log::{Block, Happened, YardLog};
use crate::modes::Mode;
use crate::record::assembly::PausedBy;
use crate::record::body::{Body, View};
use crate::record::datum::Datum;
use crate::record::line::{GateId, SPEC_APPROVED};

use super::{Approval, Breach, CHECKS, Facts, Gate, Rule, VIEW, gate};

/// Where a sub-assembly stands on its way to its gate spec approved, as its Yard Log holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubPart {
    /// Whether its turn may end: its gate spec approved passed, the agent sent the person a
    /// submission since its latest `spec-change` view, or the main was sent back since that view.
    pub settled: bool,
    /// Each node and decision its latest view found differing from its part, in words.
    pub differs: Vec<String>,
}

impl SubPart {
    /// Where the sub-assembly whose Yard Log is `log` stands; none where `log` is no
    /// sub-assembly's. Before its first view, what counts is what happened since its current cycle
    /// started.
    #[must_use]
    pub fn of(log: &YardLog) -> Option<Self> {
        let assembly = log.assembly()?;
        if !log.is_sub_assembly() {
            return None;
        }
        let view = latest_view(log);
        let since = (view.map(|view| when(&view.current().act)))
            .or_else(|| assembly.current().map(|cycle| when(&cycle.act)));
        let after = |act: &Act| since.is_none_or(|since| when(act) >= since);
        let asked = (log.root.submissions.iter())
            .flat_map(|submission| &submission.changes)
            .any(|change| change.what == Happened::Sent && after(&change.act));
        let returned = (assembly.pauses.iter())
            .any(|pause| matches!(pause.by, PausedBy::Main(_)) && after(&pause.deed.act));
        let gate = GateId::parse(SPEC_APPROVED).expect("the gate of Specify");
        Some(Self {
            settled: gates::passed(log, &gate) || asked || returned,
            differs: view.map(differing).unwrap_or_default(),
        })
    }
}

/// The breach of the end of a main agent's turn in `mode`, kept going once already where
/// `kept_going` says so, under `facts`.
pub(super) fn turn_end(mode: Mode, kept_going: bool, facts: Facts) -> Option<Breach> {
    if mode != Mode::Spec || kept_going {
        return None;
    }
    let breach = |what: &'static str, steps| Breach {
        rule: Rule::TurnEndInSpec,
        mode,
        what: what.into(),
        steps,
    };
    match facts.part {
        Some(part) => (!part.settled).then(|| {
            breach(
                "the turn would end in `spec` with the sub-assembly's part neither passed nor put \
                 to the person.",
                steps(facts.gate, part),
            )
        }),
        None => (!matches!(facts.gate.approval, Approval::Open | Approval::Approved)
            && !facts.gate.preapproved)
            .then(|| {
                breach(
                    "the turn would end in `spec` with no approval of the specification sent.",
                    gate(facts.gate, false),
                )
            }),
    }
}

/// The steps left to a sub-assembly whose specification stands at `gate`, none of them an
/// approval of its own.
fn steps(gate: Gate, part: &SubPart) -> Vec<String> {
    let mut steps = Vec::new();
    if gate.checks_pass != Some(true) {
        steps.push(CHECKS.to_owned());
    }
    if !gate.view_at_root {
        steps.push(VIEW.to_owned());
    } else if part.differs.is_empty() {
        steps.push(
            "Ask the person, in a question of the stage, how to go on from what the view's report \
             says under `part`."
                .to_owned(),
        );
    } else {
        steps.push(format!(
            "Correct each node that differs from the sub-assembly's part, and record the view \
             again: {}.",
            part.differs.join("; ")
        ));
        steps.push(
            "Where the part itself must change, ask the person whether to send the main Assembly \
             back: a change of the part goes through the main's Specify."
                .to_owned(),
        );
    }
    steps
}

/// When an Act was made, by its time and then its revision.
const fn when(act: &Act) -> (Time, u64) {
    (act.at, act.revision)
}

/// The `spec-change` view of `log` recorded last, by its time and then its revision.
fn latest_view(log: &YardLog) -> Option<&Block> {
    let views = log.blocks().filter(
        |block| matches!(&block.current().body, Body::Loft(loft) if loft.view == View::SpecChange),
    );
    views.max_by_key(|block| when(&block.current().act))
}

/// Each node and decision the report of the view `block` names under `part` as differing from the
/// sub-assembly's part, in words.
fn differing(block: &Block) -> Vec<String> {
    let Body::Loft(loft) = &block.current().body else {
        return Vec::new();
    };
    let differs = field(&loft.report, "part").and_then(|part| field(part, "differs"));
    let Some(Datum::List(nodes)) = differs else {
        return Vec::new();
    };
    let text = |node, name| match field(node, name) {
        Some(Datum::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let said = nodes.iter().filter_map(|node| {
        let how = match text(node, "how")? {
            "lacking" => "the tree lacks it",
            "unremoved" => "the part removes it",
            "otherwise" => "the tree holds it otherwise than the part",
            _ => "it lies outside the part, and the tree holds it otherwise than the base",
        };
        let (kind, name, key) = (text(node, "kind")?, text(node, "name")?, text(node, "key")?);
        Some(format!("the {kind} `{name}` ({key}): {how}"))
    });
    said.collect()
}

/// The field `name` of `datum`, where it is a map that holds one.
fn field<'a>(datum: &'a Datum, name: &str) -> Option<&'a Datum> {
    match datum {
        Datum::Map(fields) => (fields.iter())
            .find(|(field, _)| field == name)
            .map(|(_, value)| value),
        _ => None,
    }
}
