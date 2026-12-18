//! The search for near-duplicate names, `LQ-008`: it reports the pairs that a comparison of every
//! two names gives, in far less time.

use std::time::{Duration, Instant};

use loftspec::identity::Key;
use loftspec::ids::DocumentId;
use loftspec::inspect::lint::RuleId;
use loftspec::model::document::Document;
use proptest::prelude::*;

use crate::common::check::lint::{configured, findings, keys_of};
use crate::common::{component, key, requirement, root, small_document};

/// The keys of every two names that are equal, whatever their length, or that both hold `minimum`
/// words and whose similarity reaches `threshold` hundredths: the size of the words' multiset
/// intersection over the size of their union.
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
        let found = keys_of(&configured(&document, &yaml), RuleId::Lq008);
        prop_assert_eq!(found, pairs_by_definition(&names, threshold, minimum));
    }
}

/// The small document with `count` more Requirements of the statements that `statement` gives.
fn with_requirements(count: u32, mut statement: impl FnMut(u32) -> String) -> Document {
    let mut document = small_document();
    document.products[0].feature_groups[0].features[0]
        .requirements
        .extend(
            (0..count).map(|index| requirement(key(1_000 + index), &statement(index), Vec::new())),
        );
    document
}

/// Requires that the linter takes less than eight times as long for four times the Requirements.
///
/// Comparing every two names takes sixteen times as long, and the rest of the linter's work four
/// times; the bound lies between the two. Other work on the machine can only lengthen a run, so
/// the shortest runs count: of several over the small document, and of as many over the large one
/// as it takes to keep the bound, up to five.
fn assert_growth(document: impl Fn(u32) -> Document) {
    let timed = |document: &Document| {
        let start = Instant::now();
        assert_eq!(
            keys_of(&findings(document), RuleId::Lq008),
            Vec::<Vec<Key>>::new()
        );
        start.elapsed()
    };
    let (small, large) = (document(2_000), document(8_000));
    let least = (0..5).map(|_| timed(&small)).min().unwrap();
    let mut most = Duration::MAX;
    let kept = (0..5).any(|_| {
        most = most.min(timed(&large));
        most < least * 8
    });
    assert!(
        kept,
        "2,000 Requirements took {least:?} and 8,000 took {most:?}"
    );
}

/// The statements share their common words and draw the others from one vocabulary, as those of
/// one specification do.
#[test]
fn four_times_the_statements_of_one_vocabulary_lint_in_less_than_eight_times_the_time() {
    assert_growth(|count| {
        let mut state = 64_u32;
        let mut word = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            format!("word{}", (state >> 16) % 2_000)
        };
        with_requirements(count, |_| {
            let words: Vec<String> = (0..10).map(|_| word()).collect();
            format!("The writer shall keep the {}.", words.join(" "))
        })
    });
}

/// The statements differ in one word, too much of a short name to be near-duplicates.
#[test]
fn four_times_the_statements_of_one_template_lint_in_less_than_eight_times_the_time() {
    assert_growth(|count| {
        with_requirements(count, |index| {
            format!("The writer shall keep the word{index}.")
        })
    });
}
