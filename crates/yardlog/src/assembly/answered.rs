//! How an Assembly's spec diff answers its intent: the points of the intent, the nodes the spec
//! diff adds, changes or removes that meet a point, those beyond the intent, the decisions that
//! bear on them, and the nodes the answer gives a sub-assembly. The nodes are those of the
//! recorded `spec-change` view, whose report lists each one under `status.base`, gives the node
//! above it in `graph.nodes` and the nodes it references in `graph.edges` and `graph.mentions`.

use std::collections::{BTreeMap, BTreeSet};

use crate::log::{Block, Version, YardLog};
use crate::record::answer::Answer;
use crate::record::body::{Body, Decision, words};
use crate::record::datum::Datum;
use crate::record::intent::{Intent, SubPlan};
use crate::record::keys::Key;

/// One point of an intent: an aim, with its reason, or a thing the work keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point<'a> {
    pub number: u32,
    pub words: &'a str,
    pub because: Option<&'a str>,
    /// Whether it is an aim, and not a thing the work keeps.
    pub is_aim: bool,
}

/// The points of `intent` by their numbers, from 1: its aims, then what it keeps.
pub fn points(intent: &Intent) -> impl Iterator<Item = Point<'_>> {
    let aims = (intent.aims.iter()).map(|aim| (&aim.what, aim.because.as_deref(), true));
    let keeps = intent.keeps.iter().map(|kept| (kept, None, false));
    (1..)
        .zip(aims.chain(keeps))
        .map(|(number, (words, because, is_aim))| Point {
            number,
            words,
            because,
            is_aim,
        })
}

/// Each sub-assembly of the split of `intent` with its number, from 1, in order.
pub fn subs(intent: &Intent) -> impl Iterator<Item = (u32, &SubPlan)> {
    (1..).zip(&intent.split)
}

/// The sub-assembly `number` of the split of `intent`, where it holds one.
#[must_use]
pub fn sub(intent: &Intent, number: u32) -> Option<&SubPlan> {
    subs(intent).find_map(|(at, planned)| (at == number).then_some(planned))
}

/// The sub-assembly `planned` of a split, in words: by its number `number`, and its name where it
/// has one.
#[must_use]
pub fn sub_in_words(number: u32, planned: &SubPlan) -> String {
    match &planned.name {
        Some(name) => format!("the sub-assembly {number} (\"{name}\")"),
        None => format!("the sub-assembly {number}"),
    }
}

/// The sub-assembly `number` of the split of the main Assembly whose Yard Log is `main`, in words,
/// as [`sub_in_words`] gives it.
#[must_use]
pub fn sub_of_main_in_words(main: &YardLog, number: u32) -> String {
    match asked(main).and_then(|intent| sub(intent, number)) {
        Some(planned) => sub_in_words(number, planned),
        None => format!("the sub-assembly {number}"),
    }
}

words! {
    /// What a spec diff does to a node: it adds it, changes it or removes it.
    Touch { Added = "added", Changed = "changed", Removed = "removed" }
}

words! {
    /// How a node or decision of a sub-assembly's tree differs from what its part asks: the part
    /// adds or changes it and the tree lacks it, the part removes it and the tree holds it, the
    /// tree holds it otherwise than the part has it, or it is not in the part and the tree holds
    /// it otherwise than the base.
    How {
        Lacking = "lacking",
        Unremoved = "unremoved",
        Otherwise = "otherwise",
        Outside = "outside",
    }
}

/// One node a spec diff adds, changes or removes, as its report names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touched<'a> {
    pub key: Key,
    pub kind: &'a str,
    pub name: &'a str,
    pub touch: Touch,
}

/// A node beyond the intent, with the decisions that bear on it, on a node above it or on one
/// beneath it that is beyond the intent too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beyond<'a> {
    pub node: Key,
    pub decisions: Vec<&'a Block>,
}

/// The intent a spec diff answers now: the one agreed, where it holds aims. One that an earlier
/// `loft` recorded holds none, and its spec diff is sent with words.
#[must_use]
pub fn asked(log: &YardLog) -> Option<&Intent> {
    super::gates::agreed(log).filter(|intent| !intent.aims.is_empty())
}

/// The answer to the intent that the version `version` of an `approval` holds, where it answers
/// any point.
#[must_use]
pub fn answer(version: &Version) -> Option<&Answer> {
    match &version.body {
        Body::Approval(approval) => {
            Some(&approval.answer).filter(|answer| !answer.answers.is_empty())
        }
        _ => None,
    }
}

/// What a spec diff changes: its nodes in the order its report lists them, the node above each
/// node the report draws, the Interfaces it draws, and the nodes each edge it draws from a node,
/// or each mention it gives beside them, reaches, by their keys, with the edge's kind, in the
/// order the report gives them.
pub(crate) struct Change<'a> {
    touched: Vec<Touched<'a>>,
    above: BTreeMap<Key, Key>,
    interfaces: BTreeSet<Key>,
    edges: BTreeMap<Key, Vec<(Key, &'a str)>>,
}

/// The value of the field `name` of a report's mapping `entry`.
pub(crate) fn field<'a>(entry: &'a Datum, name: &str) -> Option<&'a Datum> {
    match entry {
        Datum::Map(fields) => (fields.iter())
            .find(|(field, _)| field == name)
            .map(|(_, value)| value),
        _ => None,
    }
}

/// The items of a report's list, or none where `list` is no list.
pub(crate) fn items(list: &Datum) -> &[Datum] {
    match list {
        Datum::List(items) => items,
        _ => &[],
    }
}

/// The text of the field `name` of a report's mapping `entry`, where it holds text.
pub(crate) fn text<'a>(entry: &'a Datum, name: &str) -> Option<&'a str> {
    match field(entry, name) {
        Some(Datum::Text(text)) => Some(text),
        _ => None,
    }
}

fn key(entry: &Datum, name: &str) -> Option<Key> {
    Key::parse(text(entry, name)?).ok()
}

impl<'a> Change<'a> {
    pub(crate) fn of(report: &'a Datum) -> Self {
        let base = field(report, "status").and_then(|status| field(status, "base"));
        let touched = [Touch::Added, Touch::Changed, Touch::Removed]
            .into_iter()
            .filter_map(|touch| Some((touch, field(base?, touch.as_str())?)))
            .flat_map(|(touch, list)| items(list).iter().map(move |entry| (touch, entry)))
            .filter_map(|(touch, entry)| {
                Some(Touched {
                    key: key(entry, "key")?,
                    kind: text(entry, "kind").unwrap_or("node"),
                    name: text(entry, "name").unwrap_or_default(),
                    touch,
                })
            })
            .collect();
        let graph = field(report, "graph");
        let drawn = |list: &str| graph.and_then(|graph| field(graph, list)).map(items);
        let nodes = drawn("nodes").unwrap_or_default();
        let above = (nodes.iter())
            .filter_map(|node| Some((key(node, "key")?, key(node, "parent")?)))
            .collect();
        let interfaces = (nodes.iter())
            .filter(|node| text(node, "kind") == Some("interface"))
            .filter_map(|node| key(node, "key"))
            .collect();
        // The edges the diagram draws, and the `mentions` it gives beside them.
        let linked = drawn("edges").unwrap_or_default().iter();
        let mentioned = drawn("mentions").unwrap_or_default().iter();
        let mut edges: BTreeMap<Key, Vec<(Key, &str)>> = BTreeMap::new();
        for (from, to, kind) in linked.chain(mentioned).filter_map(|edge| {
            let kind = text(edge, "kind").unwrap_or_default();
            Some((key(edge, "from")?, key(edge, "to")?, kind))
        }) {
            edges.entry(from).or_default().push((to, kind));
        }
        Self {
            touched,
            above,
            interfaces,
            edges,
        }
    }

    /// The Features, Requirements and criteria among the touched nodes, as [`spec_reach`] counts
    /// them.
    pub(crate) fn spec_reach(&self) -> [u32; 3] {
        spec_reach(&self.touched)
    }

    /// Each touched node whose key `left` does not hold, in the order the report lists them.
    pub(crate) fn but(&self, left: &BTreeSet<Key>) -> Vec<Touched<'a>> {
        (self.touched.iter().copied())
            .filter(|node| !left.contains(&node.key))
            .collect()
    }

    /// The touched nodes of the part of a sub-assembly whose aims the answer names the nodes
    /// `named` under, in the order the report lists them: each of them and each beneath one of
    /// them; then, until no more come, each node the change adds that a node of the part
    /// references, through an edge the report draws from it or a mention it gives of it, or holds
    /// beneath it, and each Requirement, with its criteria, that the change adds or changes in an
    /// Interface a node of the part provides or requires. A Component the change adds comes with
    /// its Constraints in the first part that holds it, and what they reference with them;
    /// `brought` keeps the Components the parts before this one brought: a later part holds such a
    /// Component without its Constraints, but for one named or one a node of the part references.
    pub(crate) fn part(
        &self,
        named: &BTreeSet<Key>,
        brought: &mut BTreeSet<Key>,
    ) -> Vec<Touched<'a>> {
        let mut held: BTreeSet<Key> = (self.touched.iter())
            .filter(|node| self.upward(node.key).any(|key| named.contains(&key)))
            .map(|node| node.key)
            .collect();
        let earlier: Vec<Key> = brought.intersection(&held).copied().collect();
        for component in earlier {
            let constraints = self.constraints(component);
            held.retain(|key| !constraints.contains(key) || named.contains(key));
        }
        let mut reached: Vec<Key> = held.iter().copied().collect();
        while let Some(key) = reached.pop() {
            let mut new: Vec<Key> = (self.leads(key).chain(self.promised(key)))
                .filter(|found| held.insert(*found))
                .collect();
            if self.is_added(key, "component") && brought.insert(key) {
                let constraints = self.constraints(key).into_iter();
                new.extend(constraints.filter(|found| held.insert(*found)));
            }
            reached.extend(new);
        }
        (self.touched.iter().copied())
            .filter(|node| held.contains(&node.key))
            .collect()
    }

    /// Whether the change adds `key` as a node of `kind`.
    fn is_added(&self, key: Key, kind: &str) -> bool {
        (self.touched.iter())
            .any(|node| node.key == key && node.kind == kind && node.touch == Touch::Added)
    }

    /// Each node the change adds that `key` leads to: each an edge the report draws from it, or a
    /// mention it gives from it, reaches, and the node above it.
    fn leads(&self, key: Key) -> impl Iterator<Item = Key> {
        let added = |found: &Key| {
            (self.touched.iter()).any(|node| node.key == *found && node.touch == Touch::Added)
        };
        (self
            .edges
            .get(&key)
            .into_iter()
            .flatten()
            .map(|(to, _)| *to))
        .chain(self.above.get(&key).copied())
        .filter(added)
    }

    /// The touched nodes of each Interface that `key` provides or requires, through an edge the
    /// report draws from it: the Interface, and each Requirement and criterion beneath it that the
    /// change adds or changes.
    fn promised(&self, key: Key) -> Vec<Key> {
        let interfaces: Vec<Key> = (self.edges.get(&key).into_iter().flatten())
            .filter(|(to, kind)| {
                matches!(*kind, "provides" | "requires") && self.interfaces.contains(to)
            })
            .map(|(to, _)| *to)
            .collect();
        let is_promise = |node: &Touched<'_>| {
            interfaces.contains(&node.key)
                || (matches!(node.kind, "requirement" | "criterion")
                    && node.touch != Touch::Removed
                    && interfaces.iter().any(|at| self.is_beneath(node.key, *at)))
        };
        (self.touched.iter().filter(|node| is_promise(node)))
            .map(|node| node.key)
            .collect()
    }

    /// Each touched Constraint of the Component `component`, and each touched node beneath one.
    fn constraints(&self, component: Key) -> BTreeSet<Key> {
        let of_it: Vec<Key> = (self.touched.iter())
            .filter(|node| {
                node.kind == "constraint" && self.above.get(&node.key) == Some(&component)
            })
            .map(|node| node.key)
            .collect();
        (self.touched.iter())
            .filter(|node| self.upward(node.key).any(|key| of_it.contains(&key)))
            .map(|node| node.key)
            .collect()
    }

    /// `key` and each node above it, the nearest first.
    fn upward(&self, key: Key) -> impl Iterator<Item = Key> {
        std::iter::successors(Some(key), |key| self.above.get(key).copied())
    }

    /// Whether `key` lies beneath `other`.
    fn is_beneath(&self, key: Key, other: Key) -> bool {
        self.upward(key).skip(1).any(|above| above == other)
    }

    /// Each touched node that does not count once the nodes `named` do.
    fn uncounted(&self, named: &BTreeSet<Key>) -> Vec<Touched<'a>> {
        self.uncounted_among(&self.touched, named)
    }

    /// Each of the touched nodes `among` that does not count once the nodes `named` do. What
    /// counts is one of them, one beneath one of them, and one whose nodes `among` beneath it each
    /// count.
    pub(crate) fn uncounted_among(
        &self,
        among: &[Touched<'a>],
        named: &BTreeSet<Key>,
    ) -> Vec<Touched<'a>> {
        let mut deepest = among.to_vec();
        deepest.sort_by_key(|node| std::cmp::Reverse(self.upward(node.key).count()));
        let mut counted = BTreeSet::new();
        for node in deepest {
            let mut beneath = (among.iter())
                .filter(|other| self.is_beneath(other.key, node.key))
                .peekable();
            if self.upward(node.key).any(|key| named.contains(&key))
                || (beneath.peek().is_some() && beneath.all(|other| counted.contains(&other.key)))
            {
                counted.insert(node.key);
            }
        }
        (among.iter().copied())
            .filter(|node| !counted.contains(&node.key))
            .collect()
    }

    /// Each touched node that does not count once the nodes `named` do and that lies above none
    /// that does.
    fn outside(&self, named: &BTreeSet<Key>) -> Vec<Key> {
        let uncounted: Vec<Key> = (self.uncounted(named).iter())
            .map(|node| node.key)
            .collect();
        let holds_one = |key: &Key| {
            (self.touched.iter())
                .any(|node| self.is_beneath(node.key, *key) && !uncounted.contains(&node.key))
        };
        (uncounted.iter().copied())
            .filter(|key| !holds_one(key))
            .collect()
    }
}

/// Each node the spec diff whose view recorded `report` adds, changes or removes, in the order the
/// report lists them.
#[must_use]
pub fn touched(report: &Datum) -> Vec<Touched<'_>> {
    Change::of(report).touched
}

/// The Features, Requirements and criteria among `nodes`, in that order, each node counted once by
/// its key whatever the spec diff does to it, and a node of any other kind not at all.
#[must_use]
pub fn spec_reach(nodes: &[Touched<'_>]) -> [u32; 3] {
    let mut keys: [BTreeSet<Key>; 3] = Default::default();
    for node in nodes {
        let kind = match node.kind {
            "feature" => 0,
            "requirement" => 1,
            "criterion" => 2,
            _ => continue,
        };
        keys[kind].insert(node.key);
    }
    keys.map(|keys| super::count(keys.len()))
}

/// Each node `answer` names as meeting a point, once for each time it names it.
pub fn named(answer: &Answer) -> impl Iterator<Item = Key> {
    (answer.answers.iter()).flat_map(|met| met.met_by.iter().copied())
}

/// Each decision of the Assembly whose Yard Log is `log`, with its block, by its number.
fn decisions(log: &YardLog) -> Vec<(&Block, &Decision)> {
    let mut decisions: Vec<_> = (log.blocks())
        .filter_map(|block| match &block.current().body {
            Body::Decision(decision) => Some((block, decision)),
            _ => None,
        })
        .collect();
    decisions.sort_by_key(|(block, _)| block.number);
    decisions
}

/// Each node the spec diff whose view recorded `report` touches that meets no point of the intent
/// by `answer` and that no decision of `log` bears on.
#[must_use]
pub fn unexplained<'a>(log: &YardLog, answer: &Answer, report: &'a Datum) -> Vec<Touched<'a>> {
    let borne = (decisions(log).into_iter()).flat_map(|(_, decision)| decision.bears_on.clone());
    Change::of(report).uncounted(&named(answer).chain(borne).collect())
}

/// The nodes beyond the intent: each node the spec diff whose view recorded `report` touches that
/// meets no point by `answer`, with the decisions of `log` that bear on it. One above a node that
/// meets a point is none of them, and one beneath another of them is given with it and not apart.
/// An answer that answers no point gives none.
#[must_use]
pub fn beyond<'a>(log: &'a YardLog, answer: &Answer, report: &Datum) -> Vec<Beyond<'a>> {
    if answer.answers.is_empty() {
        return Vec::new();
    }
    let change = Change::of(report);
    let outside = change.outside(&named(answer).collect());
    let decisions = decisions(log);
    let is_apart = |key: &Key| !outside.iter().any(|above| change.is_beneath(*key, *above));
    (outside.iter().copied())
        .filter(is_apart)
        .map(|node| {
            let near: BTreeSet<Key> = (outside.iter().copied())
                .filter(|key| change.is_beneath(*key, node))
                .chain(change.upward(node))
                .collect();
            let decisions = (decisions.iter())
                .filter(|(_, decision)| decision.bears_on.iter().any(|key| near.contains(key)))
                .map(|(block, _)| *block)
                .collect();
            Beyond { node, decisions }
        })
        .collect()
}
