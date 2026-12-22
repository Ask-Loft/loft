//! A move of an Assembly's base put to the person (the Feature "Follow the base"). A `question`
//! that names a commit of the base in `baseMove` holds the options `loft` gives it: to go on, to
//! rebase where the branch lacks the commit, and to go back to each station before the
//! Assembly's to which it may go back, after a rebase where the branch lacks the commit; its
//! answer naming a station sends the Assembly there. While the move the branch lacks touches an
//! Assembly at Specify, QA or Ship, and no answer of the person to such a question names its tip
//! or a later commit, the Assembly's gates hold; and while the latest rebase brought a change to a
//! spec node the Assembly holds to, and no answer names its new merge base or a later commit, its
//! tasks and gates hold. A run of a check counts toward the ship request from the latest rebase
//! on. git and the specification are the caller's to read, so it passes in what they give as
//! [`BaseFacts`].

use std::collections::{BTreeMap, BTreeSet};

use crate::assembly::{qa, returns, standing};
use crate::log::{Given, YardLog};
use crate::query;
use crate::record::body::{BaseMove, Body, Choice, Touched, TouchedNode};
use crate::record::line::{Line, QA, SHIP, SPECIFY, StationId};

/// The option of a base-move question that goes on at the Assembly's station.
const GO_ON: &str = "Go on";
/// The option of a base-move question that rebases at the Assembly's station.
pub(crate) const REBASE: &str = "Rebase";
/// The start of the option of a base-move question that rebases and goes back to a station.
pub(crate) const REBASE_AND_BACK: &str = "Rebase and go back to ";
/// The start of the option of a base-move question that goes back to a station.
const BACK: &str = "Go back to ";

/// What the caller learned of an Assembly's base for a write, an answer or the record of a pull
/// request, which only git and the specification know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseFacts {
    /// The branch's merge base with its base, as git last fetched the base, that the change finds.
    pub merge_base: Option<String>,
    /// The move of the base the branch lacks, where it touches the Assembly.
    pub moving: Option<Moving>,
    /// The latest change of the merge base the Assembly keeps, where it brought a change to a
    /// spec node the Assembly holds to.
    pub rebased: Option<Rebased>,
    /// Each commit a base-move question of the batch names, as git answers for it.
    pub asked: BTreeMap<String, Asked>,
}

/// The move of the base the branch lacks, from its merge base to the base's tip, where it touches
/// the Assembly: that tip, what of the Assembly it touches, and each commit a base-move question
/// names that is that tip or a later commit of the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moving {
    pub tip: String,
    pub touched: Touched,
    pub settled_by: BTreeSet<String>,
}

/// A rebase: the latest change of the merge base the Assembly keeps, from the merge base it left
/// to the one it found, with each spec node the commits between them changed that the Assembly's
/// approved spec diff adds, changes or removes, or that its answer to the intent names, and each
/// commit a base-move question names that is the new merge base or a later commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebased {
    pub from: String,
    pub to: String,
    pub nodes: Vec<TouchedNode>,
    pub settled_by: BTreeSet<String>,
}

/// A commit a base-move question of a batch names, as git answers for it: the full id of the
/// commit the name resolves to now, which the question keeps in its place, so that a name that
/// moves on, such as a branch's, settles no later move; whether the base, as git last fetched it,
/// holds that commit, whether the branch holds it, and what of the Assembly the move up to it
/// touches, which the question keeps. A name git resolves to no commit is held by no base.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    pub commit: Option<String>,
    pub on_base: bool,
    pub held: bool,
    pub touched: Touched,
}

/// The options of a base-move question of the Assembly whose Yard Log is `log`, on its `line`,
/// whose commit the branch holds where `held` says: to go on; where it does not hold it, to rebase
/// at the Assembly's station; and to go back to each station before the Assembly's to which it may
/// go back, the nearest first, after a rebase where the branch does not hold the commit. A
/// sub-assembly goes back no further than Build.
#[must_use]
pub(crate) fn options(log: &YardLog, line: &Line, held: bool) -> Vec<Choice> {
    let at = log.assembly().and_then(standing::place).unwrap_or(0);
    let choice = |label: String, detail: String| Choice {
        label,
        detail: Some(detail),
        recommended: false,
    };
    let mut options = vec![choice(
        GO_ON.to_owned(),
        "Keep the Assembly where it is, without the move.".to_owned(),
    )];
    if !held {
        options.push(choice(
            REBASE.to_owned(),
            "Rebase onto the move and keep the Assembly where it is.".to_owned(),
        ));
    }
    let before = line.stations[..at].iter().enumerate().rev();
    for (_, station) in before.filter(|(to, _)| !returns::kept_from(log, *to, false)) {
        let (label, detail) = if held {
            (
                BACK,
                format!("Send the Assembly back to {}.", station.title),
            )
        } else {
            (
                REBASE_AND_BACK,
                format!(
                    "Rebase onto the move and send the Assembly back to {}.",
                    station.title
                ),
            )
        };
        options.push(choice(format!("{label}{}", station.title), detail));
    }
    options
}

/// Where the person's answer to a base-move question on the move `moved`, the first of the labels
/// `chosen`, sends the Assembly on `line`, with the move as the return's reason: its commit, and
/// the files and the spec nodes it touched; none where the answer goes on or rebases at the
/// Assembly's station.
#[must_use]
pub(crate) fn sent_back<'a>(
    line: &'a Line,
    moved: &BaseMove,
    chosen: &[String],
) -> Option<(&'a StationId, String)> {
    let chosen = chosen.first()?;
    let title = (chosen.strip_prefix(REBASE_AND_BACK)).or_else(|| chosen.strip_prefix(BACK))?;
    let station = line
        .stations
        .iter()
        .find(|station| station.title == title)?;
    let reason = format!(
        "The move of the base to `{}` touches {}.",
        moved.commit,
        touched_words(&moved.touched)
    );
    Some((&station.id, reason))
}

/// Whether a move that touched `touched` touches the Assembly at all: a file or a spec node of it.
#[must_use]
pub fn touches_any(touched: &Touched) -> bool {
    !touched.files.is_empty() || !touched.nodes.is_empty()
}

/// The files and the spec nodes `touched` names, as a sentence names them.
fn touched_words(touched: &Touched) -> String {
    let files = (!touched.files.is_empty()).then(|| {
        let files: Vec<String> = touched.files.iter().map(|f| format!("`{f}`")).collect();
        format!("the files {}", files.join(", "))
    });
    let nodes =
        (!touched.nodes.is_empty()).then(|| format!("the spec nodes {}", nodes(&touched.nodes)));
    match (files, nodes) {
        (Some(files), Some(nodes)) => format!("{files} and {nodes}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => "nothing of the Assembly".to_owned(),
    }
}

/// Each of `nodes` by its kind, its name and its key.
fn nodes(nodes: &[TouchedNode]) -> String {
    let named: Vec<String> = (nodes.iter())
        .map(|node| format!("{} \"{}\" (`{}`)", node.kind, node.name, node.key))
        .collect();
    named.join(", ")
}

/// The commit each base-move question of `log` that the person answered names, with the labels
/// they chose.
fn answers(log: &YardLog) -> impl Iterator<Item = (&str, &[String])> {
    log.blocks().filter_map(|block| {
        let Body::Question(question) = &block.current().body else {
            return None;
        };
        let moved = question.base_move.as_ref()?;
        match &query::counted(log, block)?.given {
            Given::Answer { chosen, .. } => Some((moved.commit.as_str(), chosen.as_slice())),
            Given::Outcome { .. } => None,
        }
    })
}

/// The commits the base-move questions of `log` name that the person answered.
pub fn answered(log: &YardLog) -> impl Iterator<Item = &str> {
    answers(log).map(|(commit, _)| commit)
}

/// The commits the base-move questions of `log` name that the person answered with a rebase: at
/// the Assembly's station, or with a return to a station before it.
pub fn rebase_chosen(log: &YardLog) -> impl Iterator<Item = &str> {
    answers(log).filter_map(|(commit, chosen)| {
        let first = chosen.first()?;
        (first == REBASE || first.starts_with(REBASE_AND_BACK)).then_some(commit)
    })
}

/// Whether an answer of the person to a base-move question of `log` names one of `settled_by`.
fn settled(log: &YardLog, settled_by: &BTreeSet<String>) -> bool {
    answered(log).any(|commit| settled_by.contains(commit))
}

/// Whether the Assembly whose Yard Log is `log` stands at a station whose gates a move of its base
/// holds while it waits on the person: Specify, QA or Ship, where a rebase would undo an approval
/// or QA's proof.
#[must_use]
pub fn holds_gates(log: &YardLog) -> bool {
    (log.assembly().and_then(|assembly| assembly.current()))
        .is_some_and(|cycle| [SPECIFY, QA, SHIP].contains(&cycle.station.as_str()))
}

/// The revision from which a run of a check counts toward the ship request of the Assembly whose
/// Yard Log is `log`, as a write that finds the merge base `facts` gives leaves it: that write's
/// own where it finds the merge base other than the one kept, as after a rebase no write has
/// recorded yet; else that of the latest change of the merge base kept.
#[must_use]
pub(crate) fn runs_from(log: &YardLog, facts: &BaseFacts) -> u64 {
    let kept = (log.assembly())
        .and_then(|assembly| assembly.merge_bases.last())
        .map(|kept| kept.commit.as_str());
    match (kept, facts.merge_base.as_deref()) {
        (Some(kept), Some(found)) if kept != found => log.root.revision,
        _ => qa::rebased_at(log).unwrap_or(0),
    }
}

/// The move of the base that waits on the person while the Assembly whose Yard Log is `log` is at
/// Specify, QA or Ship, as `facts` gives it, in the words of a refusal: one that touches the
/// Assembly, whose tip no answer of the person to a base-move question names, nor a later commit,
/// named with what it touches and saying to ask the person with a base-move question.
#[must_use]
pub fn move_waits(log: &YardLog, facts: &BaseFacts) -> Option<String> {
    if !holds_gates(log) {
        return None;
    }
    let moving = (facts.moving.as_ref()).filter(|moving| touches_any(&moving.touched))?;
    (!settled(log, &moving.settled_by)).then(|| {
        format!(
            "the base moved to `{tip}`, and the move touches {}: ask the person with a base-move \
             question, a `question` whose `baseMove` names `{tip}`, and go on as they answer",
            touched_words(&moving.touched),
            tip = moving.tip,
        )
    })
}

/// The rebase that waits on the person, as `facts` gives it, in the words of a refusal: one that
/// brought a change to a spec node the Assembly whose Yard Log is `log` holds to, whose new merge
/// base no answer of the person to a base-move question names, nor a later commit, named by those
/// nodes and saying to ask the person with a base-move question.
#[must_use]
pub(crate) fn rebase_waits(log: &YardLog, facts: &BaseFacts) -> Option<String> {
    log.assembly()?;
    let rebased = facts
        .rebased
        .as_ref()
        .filter(|rebased| !rebased.nodes.is_empty())?;
    (!settled(log, &rebased.settled_by)).then(|| {
        format!(
            "a rebase brought into the branch a change to the spec nodes {} that the approved \
             spec diff or its answer to the intent holds: ask the person with a base-move \
             question, a `question` whose `baseMove` names `{}` or a later commit of the base, \
             and go on as they answer",
            nodes(&rebased.nodes),
            rebased.to,
        )
    })
}
