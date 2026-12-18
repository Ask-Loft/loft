//! The names and aliases of the term list as `SH-011` and `LQ-010` compare them: as words in
//! lower case, the last one in the singular or the plural. Whether a word is a plural is asked of
//! two words, never guessed from one: `aliases` is the plural of `alias`, and `databases` of
//! `database`.

use crate::base::text::{lowercase, token_ranges};

/// The words that end in `s` and are no plural, though the word without the `s` is a word or a
/// name a text may use, published as `testdata/golden/words-in-s.txt`. `LQ-010` and `SH-011`
/// keep each apart from that word, as `news` from `new`.
pub const WORDS_IN_S: &[&str] = &[
    "acoustics",
    "aerodynamics",
    "aesthetics",
    "amqps",
    "analytics",
    "athletics",
    "basics",
    "canvas",
    "corps",
    "customs",
    "dynamics",
    "economics",
    "electronics",
    "ethics",
    "forensics",
    "ftps",
    "genetics",
    "goods",
    "https",
    "hydraulics",
    "imaps",
    "informatics",
    "kinetics",
    "ldaps",
    "lens",
    "linguistics",
    "logistics",
    "mathematics",
    "means",
    "mqtts",
    "news",
    "odds",
    "optics",
    "physics",
    "pneumatics",
    "politics",
    "premises",
    "robotics",
    "semantics",
    "smtps",
    "species",
    "statics",
    "thanks",
    "thermodynamics",
];

/// A name or alias as compared.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Name {
    words: Vec<String>,
    /// Whether its capitals say that its one word is no plural, as those of `Windows` do.
    proper: bool,
}

impl Name {
    pub fn read(text: &str) -> Self {
        let written: Vec<&str> = token_ranges(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        Self {
            words: written.iter().map(|word| lowercase(word)).collect(),
            proper: matches!(written[..], [word] if is_proper(word)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The words of this name and `other` in the singular, where the two are one name.
    pub fn shared<'a>(&'a self, other: &'a Self) -> Option<&'a [String]> {
        if self.words == other.words || other.is_plural_of(&self.words) {
            Some(&self.words)
        } else {
            self.is_plural_of(&other.words).then_some(&other.words)
        }
    }

    /// Whether this alias is the name of its own term, `name`. Both denote one concept, so the
    /// capitals of one say nothing against it: `Records` is the plural of `record`.
    pub fn repeats(&self, name: &Self) -> bool {
        self.words == name.words
            || is_plural_phrase(&self.words, &name.words)
            || is_plural_phrase(&name.words, &self.words)
    }

    /// Where the name first occurs in `tokens`, the words of a text in lower case.
    pub fn position(&self, tokens: &[String]) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        tokens.windows(self.words.len()).position(|run| {
            run == self.words || is_plural_phrase(run, &self.words) || self.is_plural_of(run)
        })
    }

    fn is_plural_of(&self, words: &[String]) -> bool {
        !self.proper && is_plural_phrase(&self.words, words)
    }
}

/// Whether a word holds a capital and is not a plural acronym, such as `APIs`.
fn is_proper(word: &str) -> bool {
    let plural_acronym = word
        .strip_suffix('s')
        .is_some_and(|acronym| acronym.chars().all(char::is_uppercase));
    word.chars().any(char::is_uppercase) && !plural_acronym
}

/// Whether `plural` is `singular` with its last word in the plural.
fn is_plural_phrase(plural: &[String], singular: &[String]) -> bool {
    match (plural.split_last(), singular.split_last()) {
        (Some((plural, before)), Some((singular, lead))) => {
            before == lead && is_plural(plural, singular)
        }
        _ => false,
    }
}

/// Whether `plural` is the regular plural of `singular`, both in lower case. Three letters hold no
/// plural, so that `its` is none of `it`, and four only one by `s`, so that `does` is none of `do`.
fn is_plural(plural: &str, singular: &str) -> bool {
    let takes_es = |word: &str| {
        ["s", "x", "z", "ch", "sh", "o"]
            .iter()
            .any(|end| word.ends_with(end))
    };
    let ends_in_ies = || {
        let stem = singular.strip_suffix('y');
        stem.is_some() && plural.strip_suffix("ies") == stem
    };
    let fewest_letters = match plural.strip_prefix(singular) {
        Some("s") if !singular.ends_with('s') => 4,
        Some("es") if takes_es(singular) => 5,
        None if ends_in_ies() => 5,
        _ => return false,
    };
    plural.chars().count() >= fewest_letters && WORDS_IN_S.binary_search(&plural).is_err()
}
