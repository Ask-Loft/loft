//! `LQ-008`: two names of one kind that are equal, or whose multiset similarity reaches the
//! threshold; names shorter than the minimum take part only when equal (AC-399, AC-400, AC-644,
//! AC-645). The similarity of two names is the size of their tokens' multiset intersection over
//! the size of its union. A criterion means something only under its Requirement, and siblings
//! that differ in a word enumerate cases, so criteria are compared only with the other criteria
//! of their Requirement and only for identical tokens.
//!
//! The rule does not visit every pair, whose number grows with the square of the names': equal
//! names meet under their tokens, and near names under one of their rarest tokens.

use std::collections::{BTreeMap, HashMap};

use crate::identity::Key;
use crate::ids::NodeId;
use crate::inspect::lint::context::Context;
use crate::inspect::lint::text::tokens;
use crate::inspect::lint::{LintConfig, Raw, RuleId, Similarity};
use crate::kind::NodeKind;

/// The names compared with one another: every node of a kind, or the criteria of one Requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Kind(NodeKind),
    Criteria(Option<NodeId>),
}

/// A name as token numbers: in order, and sorted for counting.
struct Name {
    key: Key,
    tokens: Vec<u32>,
    sorted: Vec<u32>,
}

pub(super) fn check(context: &Context<'_>, config: &LintConfig, out: &mut Vec<Raw>) {
    let mut numbers = BTreeMap::<String, u32>::new();
    let mut groups = BTreeMap::<Group, Vec<Name>>::new();
    for item in context.items() {
        let kind = item.id.kind();
        let words = tokens(&item.name());
        if kind == NodeKind::Section || words.is_empty() {
            continue;
        }
        let tokens: Vec<u32> = words
            .into_iter()
            .map(|word| {
                let next = u32::try_from(numbers.len()).expect("fewer than 2^32 words");
                *numbers.entry(word).or_insert(next)
            })
            .collect();
        let mut sorted = tokens.clone();
        sorted.sort_unstable();
        let name = Name {
            key: item.id.key(),
            tokens,
            sorted,
        };
        let group = if kind == NodeKind::Criterion {
            Group::Criteria(item.parent)
        } else {
            Group::Kind(kind)
        };
        groups.entry(group).or_default().push(name);
    }
    let similarity = config.similarity();
    for (group, names) in &mut groups {
        let identical_only = matches!(group, Group::Criteria(_));
        names.sort_unstable_by_key(|name| name.key);
        let mut pairs = equal_pairs(names);
        if !identical_only {
            pairs.extend(near_pairs(names, numbers.len(), similarity));
        }
        out.extend(pairs.into_iter().map(|(left, right)| {
            let message = "The names are near-duplicates within their kind.";
            Raw::new(
                RuleId::Lq008,
                vec![names[left].key, names[right].key],
                message,
            )
        }));
    }
}

/// Every two names of the same tokens in the same order, the earlier first.
fn equal_pairs(names: &[Name]) -> Vec<(usize, usize)> {
    let mut earlier = HashMap::<&[u32], Vec<usize>>::new();
    let mut pairs = Vec::new();
    for (right, name) in names.iter().enumerate() {
        let equal = earlier.entry(&name.tokens).or_default();
        pairs.extend(equal.iter().map(|left| (*left, right)));
        equal.push(right);
    }
    pairs
}

/// Every two names of the minimum length that are [`near`] and not equal, the earlier first, found without visiting
/// every pair.
///
/// A name is the set of its [`Element`]s, so that the multiset intersection of two names is the
/// intersection of their sets. Put the elements of every name in one order: where two names share
/// `n` elements, the first of them has the others after it, so it lies among the first
/// `len - n + 1` elements of each. Only names that meet among those are compared. The order puts
/// the rarest tokens first, so that few names meet.
///
/// Two names that reach the threshold `t` share at least `t` of the elements of each. Of the
/// shorter they share more, `2t / (1 + t)`: the intersection is at least `t / (1 + t)` of the two
/// lengths together. So the names are taken from the shortest. Each first looks for the names
/// before it under the elements that `t` asks, and is then held, for the names after it, under
/// those that `2t / (1 + t)` asks, which are no more and often fewer.
fn near_pairs(names: &[Name], words: usize, similarity: Similarity) -> Vec<(usize, usize)> {
    let mut uses = vec![0_u32; words];
    for token in names.iter().flat_map(|name| &name.sorted) {
        uses[*token as usize] += 1;
    }
    let mut shortest_first: Vec<usize> = (0..names.len())
        .filter(|index| names[*index].sorted.len() >= similarity.min_tokens)
        .collect();
    shortest_first.sort_by_key(|index| names[*index].sorted.len());
    let threshold = u64::from(similarity.threshold);
    let mut holders = HashMap::<Element, Vec<usize>>::new();
    let mut pairs = Vec::new();
    for index in shortest_first {
        let name = &names[index];
        let mut elements = elements(&name.sorted);
        elements.sort_unstable_by_key(|element| (uses[element.0 as usize], *element));
        let mut met: Vec<usize> = leading(&elements, threshold, 1_000_000)
            .iter()
            .filter_map(|element| holders.get(element))
            .flatten()
            .copied()
            .collect();
        met.sort_unstable();
        met.dedup();
        met.retain(|other| {
            names[*other].tokens != name.tokens && near(&names[*other], name, similarity.threshold)
        });
        pairs.extend(
            met.into_iter()
                .map(|other| (index.min(other), index.max(other))),
        );
        for element in leading(&elements, 2 * threshold, 1_000_000 + threshold) {
            holders.entry(*element).or_default().push(index);
        }
    }
    pairs
}

/// The first `len - ceil(len * part / whole) + 1` of a name's `len` elements, of which a name that
/// shares `part / whole` of them shares at least one.
fn leading(elements: &[Element], part: u64, whole: u64) -> &[Element] {
    let shared = (elements.len() as u64 * part).div_ceil(whole);
    let shared = usize::try_from(shared).expect("no more than the elements");
    &elements[..=elements.len() - shared]
}

/// A token of a name and which of the name's uses of that token it is, counted from 0.
type Element = (u32, u32);

/// The elements of a name, given its sorted tokens.
fn elements(sorted: &[u32]) -> Vec<Element> {
    sorted
        .chunk_by(|left, right| left == right)
        .flat_map(|same| same.iter().copied().zip(0..))
        .collect()
}

/// Whether two names are as similar as `threshold` millionths.
fn near(left: &Name, right: &Name, threshold: u32) -> bool {
    let (short, long) = if left.sorted.len() <= right.sorted.len() {
        (left.sorted.len(), right.sorted.len())
    } else {
        (right.sorted.len(), left.sorted.len())
    };
    // The intersection is at most the shorter name and the union at least the longer one.
    if !reaches(short, long, threshold) {
        return false;
    }
    let both = intersection(&left.sorted, &right.sorted);
    reaches(
        both,
        left.sorted.len() + right.sorted.len() - both,
        threshold,
    )
}

/// Whether `part / whole` reaches `threshold` millionths.
fn reaches(part: usize, whole: usize, threshold: u32) -> bool {
    (part as u128) * 1_000_000 >= (whole as u128) * u128::from(threshold)
}

/// The size of the multiset intersection of two sorted lists.
fn intersection(left: &[u32], right: &[u32]) -> usize {
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                both += 1;
                i += 1;
                j += 1;
            }
        }
    }
    both
}
