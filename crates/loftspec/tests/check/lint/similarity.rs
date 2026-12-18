//! The search for near-duplicate names, `LQ-008`: it reports the pairs that a comparison of every
//! two names gives, without taking the time of one.

use std::time::{Duration, Instant};

use loftspec::identity::Key;
use loftspec::ids::DocumentId;
use loftspec::inspect::lint::RuleId;
use loftspec::model::document::Document;
use proptest::prelude::*;

use crate::common::check::lint::{configured, findings, keys_of};
use crate::common::{component, key, requirement, root, small_document};

/// The keys of every two names that are equal, or that both hold `minimum` words and whose
/// similarity reaches `threshold` hundredths, read off the criteria: the size of the words'
/// multiset intersection over the size of their union.
fn pairs_by_definition(names: &[Vec<&str>], threshold: usize, minimum: usize) -> Vec<Vec<Key>> {
    let near = |left: &[&str], right: &[&str]| {
        let mut rest = right.to_vec();
        let both = left
            .iter()
            .filter(|word| {
                let at = rest.iter().position(|other| other == *word);
                at.map(|at| rest.swap_remove(at)).is_some()
            })
            .count();
        let either = left.len() + right.len() - both;
        left.len().min(right.len()) >= minimum && both * 100 >= either * threshold
    };
    let mut pairs = Vec::new();
    for (index, left) in names.iter().enumerate() {
        for (other, right) in names.iter().enumerate().skip(index + 1) {
            if left == right || near(left, right) {
                pairs.push(vec![name_key(index), name_key(other)]);
            }
        }
    }
    pairs
}

fn name_key(index: usize) -> Key {
    key(u32::try_from(index).unwrap() + 1)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn the_near_duplicates_are_those_a_comparison_of_every_two_names_gives(
        names in prop::collection::vec(
            prop::collection::vec(
                prop::sample::select(vec!["a", "a", "a", "b", "b", "c", "d", "e", "f", "g"]),
                1..9,
            ),
            2..40,
        ),
        threshold in 1..=100_usize,
        minimum in 1..6_usize,
    ) {
        let mut document = Document::empty(DocumentId::new(key(0)));
        document.components = names
            .iter()
            .enumerate()
            .map(|(index, words)| root(component(name_key(index), &words.join(" "))))
            .collect();
        let yaml = format!(
            "rules:\n  - rule: LQ-008\n    threshold: {}.{:02}\n    minTokens: {minimum}\n",
            threshold / 100,
            threshold % 100,
        );
        let mut found = keys_of(&configured(&document, &yaml), RuleId::Lq008);
        found.sort();
        prop_assert_eq!(found, pairs_by_definition(&names, threshold, minimum));
    }
}

/// The small document with `count` more Requirements, whose statements share their common words
/// and draw the others from one vocabulary, as the statements of one specification do.
fn with_requirements(count: u32) -> Document {
    let mut document = small_document();
    let mut state = 64_u32;
    let mut word = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        format!("word{}", (state >> 16) % 2_000)
    };
    let requirements = (0..count).map(|index| {
        let words: Vec<String> = (0..10).map(|_| word()).collect();
        let text = format!("The writer shall keep the {}.", words.join(" "));
        requirement(key(1_000 + index), &text, Vec::new())
    });
    document.products[0].feature_groups[0].features[0]
        .requirements
        .extend(requirements);
    document
}

/// Linting four times the Requirements takes four times as long where the time grows with their
/// number, and sixteen times where it grows with its square. The bound lies between the two, and
/// the shortest of several runs leaves out what else the machine did.
#[test]
fn the_time_to_lint_grows_with_the_number_of_requirements_and_not_with_its_square() {
    let (small, large) = (with_requirements(2_000), with_requirements(8_000));
    let timed = |document: &Document| {
        let start = Instant::now();
        assert_eq!(
            keys_of(&findings(document), RuleId::Lq008),
            Vec::<Vec<Key>>::new()
        );
        start.elapsed()
    };
    let (mut least, mut most) = (Duration::MAX, Duration::MAX);
    for _ in 0..3 {
        least = least.min(timed(&small));
        most = most.min(timed(&large));
    }
    assert!(
        most < least * 8,
        "2,000 Requirements took {least:?} and 8,000 took {most:?}"
    );
}
