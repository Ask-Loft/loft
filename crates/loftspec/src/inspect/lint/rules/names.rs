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
    "alias",
    "amqps",
    "analytics",
    "athletics",
    "atlas",
    "axis",
    "basics",
    "basis",
    "bias",
    "bonus",
    "campus",
    "canvas",
    "census",
    "coaps",
    "corps",
    "corpus",
    "crisis",
    "customs",
    "does",
    "dynamics",
    "economics",
    "electronics",
    "ethics",
    "focus",
    "forensics",
    "ftps",
    "genetics",
    "genus",
    "goods",
    "https",
    "hydraulics",
    "imaps",
    "informatics",
    "ircs",
    "iris",
    "kinetics",
    "ldaps",
    "lens",
    "linguistics",
    "locus",
    "logistics",
    "lotus",
    "mathematics",
    "means",
    "minus",
    "mqtts",
    "news",
    "nexus",
    "nntps",
    "oasis",
    "odds",
    "optics",
    "opus",
    "physics",
    "plus",
    "pneumatics",
    "politics",
    "pop3s",
    "radius",
    "robotics",
    "rtmps",
    "rtsps",
    "semantics",
    "smtps",
    "species",
    "statics",
    "status",
    "thanks",
    "thermodynamics",
    "this",
    "thus",
    "virus",
];

/// A name or alias as compared.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Name {
    words: Vec<String>,
    /// Whether its capitals say that its one word is no plural, as those of `Windows` do.
    proper: bool,
    /// Whether its one word is in capitals and ends in `S`, as `CAS` does, and has no plural.
    acronym_in_s: bool,
}

impl Name {
    pub fn read(text: &str) -> Self {
        let written: Vec<&str> = token_ranges(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        let one_word = match written[..] {
            [word] => Some(word),
            _ => None,
        };
        Self {
            words: written.iter().map(|word| lowercase(word)).collect(),
            proper: one_word.is_some_and(is_proper),
            acronym_in_s: one_word.is_some_and(|word| word.ends_with('S') && in_capitals(word)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The words of this name and `other` in the singular, where the two are one name.
    pub fn shared<'a>(&'a self, other: &'a Self) -> Option<&'a [String]> {
        if self.words == other.words || other.is_plural_of(self) {
            Some(&self.words)
        } else {
            self.is_plural_of(other).then_some(&other.words)
        }
    }

    /// Whether this name is the plural of another term's name, `singular`. A capital keeps
    /// `Windows` from `window`, and says nothing where both hold one, as `Invoices` and `Invoice`
    /// do in a list in title case.
    fn is_plural_of(&self, singular: &Self) -> bool {
        let apart = self.proper && (self.acronym_in_s || !singular.proper);
        !apart && singular.has_plural(&self.words)
    }

    /// Whether this alias is the name of its own term, `name`. Both denote one concept, so the
    /// capitals of one say nothing against it: `Records` is the plural of `record`.
    pub fn repeats(&self, name: &Self) -> bool {
        are_one_phrase(&self.words, &name.words)
    }

    /// Where the name first occurs in `tokens`, the words of a text in lower case.
    pub fn position(&self, tokens: &[String]) -> Option<usize> {
        self.find(tokens, |run| {
            run == self.words
                || self.has_plural(run)
                || (!self.proper && is_plural_phrase(&self.words, run))
        })
    }

    /// Whether the name occurs in `tokens` when its capitals are not read.
    pub fn occurs(&self, tokens: &[String]) -> bool {
        self.find(tokens, |run| are_one_phrase(run, &self.words))
            .is_some()
    }

    fn find(&self, tokens: &[String], matches: impl Fn(&[String]) -> bool) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        tokens.windows(self.words.len()).position(matches)
    }

    /// Whether `words` are the plural of this name.
    fn has_plural(&self, words: &[String]) -> bool {
        !self.acronym_in_s && is_plural_phrase(words, &self.words)
    }
}

/// Whether a word holds a capital and is not a plural acronym, such as `APIs`.
fn is_proper(word: &str) -> bool {
    let plural_acronym = word.strip_suffix('s').is_some_and(in_capitals);
    word.chars().any(char::is_uppercase) && !plural_acronym
}

/// Whether a word is written in capitals, digits among them, as `MP3` is.
fn in_capitals(word: &str) -> bool {
    word.chars().all(|c| c.is_uppercase() || c.is_numeric())
}

/// Whether two phrases are the same, or one is the plural of the other.
fn are_one_phrase(left: &[String], right: &[String]) -> bool {
    left == right || is_plural_phrase(left, right) || is_plural_phrase(right, left)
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

/// Whether `plural` is the regular plural of `singular`, both in lower case. Three
/// characters hold no plural, so that `its` is none of `it`, and four only one by `s`, so that
/// `goes` is none of `go`.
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
    let fewest = match plural.strip_prefix(singular) {
        Some("s") if !singular.ends_with('s') => 4,
        Some("es") if takes_es(singular) => 5,
        None if ends_in_ies() => 5,
        _ => return false,
    };
    plural.chars().count() >= fewest && WORDS_IN_S.binary_search(&plural).is_err()
}
