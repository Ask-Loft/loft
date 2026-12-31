//! `V2-020`: a listed value that looks like a pattern and is none, such as `5XX` in capitals. The
//! binding that lists it applies and the value stands for itself, so an event matches it only
//! where the system sends the value as it is written.

use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

use super::Judged;
use crate::base::monitoring::ListedValue;
use crate::inspect::lint::{Raw, RuleId};

/// Each value listed in the binding's `reads` and `counts` that looks like a pattern and is none.
pub(super) fn check(judged: &Judged<'_>, out: &mut Vec<Raw>) {
    for entry in judged.entries() {
        let values = entry.choice.values.listed();
        for (value, position) in values.iter().zip(&entry.places.values) {
            let ListedValue::Exact(text) = value else {
                continue;
            };
            if let Some(pattern) = likeness(text) {
                // What tells the two apart may not show, so it is written as its code point.
                let shown = text.escape_default();
                let message = format!(
                    "The value `{shown}` looks like the pattern `{pattern}` and is none, so it \
                     stands for itself alone."
                );
                let path = format!("{}.{shown}", entry.path());
                out.push(judged.raw(RuleId::V2020, &path, *position, message));
            }
        }
    }
}

/// The pattern that a reader of the file takes `text` for: with each character that looks like
/// `x` as one, and with no space at either end and no character that has no width.
fn likeness(text: &str) -> Option<String> {
    let seen = text.chars().filter(|character| !has_no_width(*character));
    let seen: String = seen.map(as_seen).collect();
    match ListedValue::new(seen.trim()) {
        ListedValue::Pattern(pattern) => Some(pattern),
        ListedValue::Exact(_) => None,
    }
}

/// `character`, or `x` for the capital, the multiplication sign and the two Cyrillic letters that
/// look like it.
const fn as_seen(character: char) -> char {
    match character {
        'X' | '\u{d7}' | '\u{425}' | '\u{445}' => 'x',
        other => other,
    }
}

/// Whether `character` takes no width: a format character, such as a zero-width space or a soft
/// hyphen, or a mark set on the character before it, such as a variation selector.
fn has_no_width(character: char) -> bool {
    matches!(
        character.general_category(),
        GeneralCategory::Format | GeneralCategory::NonspacingMark
    )
}
