//! `V2-014` (F-21): a quantity stated in a decimal byte unit, such as `512 MB`, in a document
//! that also states one in a binary byte unit, such as `4 KiB`, and never says what its decimal
//! units mean. A reader then cannot tell whether `1 MB` is 1,000,000 bytes or 1,048,576.
//!
//! Every node, every decision, whatever its state, and every term's definition is read as the
//! text a Markdown reader shows, so that emphasis drops its marks, code states nothing and each
//! paragraph, list item and heading stands apart. A quantity is a number followed by a unit, with
//! nothing, one space, one no-break space or one hyphen between them; units are matched in their
//! own case, so `Mb` is neither family, and a unit before `ps`, as in `MBps`, is a rate in it. A
//! Quality Attribute's unit is read as such a text too, each unit in it a quantity. A number
//! inside a web address, or right after a letter or one of `_ / . - = ? & #`, begins no quantity,
//! except a range such as `4-16 MB`, where the number before the `-` ends in a digit and comes
//! after none of those, and a decimal such as `.5 MB`, where the `.` comes after none of those.
//!
//! A definition of a decimal unit settles every decimal unit of its power, `kB` and `KB` alike,
//! and no other, and only where no definition gives that power the other value: a document that
//! gives `MB` both 1,000,000 and 1,048,576 bytes contradicts itself. Since a false definition
//! silences every finding for its units, a definition is narrow: a count of bytes equal to the
//! unit's value, 1000^k or 1024^k, that ends its sentence,
//! given in parentheses right after the unit where no number but `1` comes before it
//! (`MB (10^6 bytes)`), or after a defining word where the unit opens a clause
//! (`1 MB = 1,000,000 bytes`, `A megabyte is 2^20 bytes`); or a term named after the unit whose
//! definition opens on its value, or on its full name, `of` and its value
//! (`A kilobyte of 1,000 bytes.`), after at most one leader or `exactly`. A decision defines a
//! unit only where it is accepted, and never in an option it did not select. A count or a
//! definition never runs on past the end of its paragraph, list item or heading.

use crate::base::text::strip_prefix_ignoring_case;
use crate::identity::Key;
use crate::inspect::lint::context::{Context, Item};
use crate::inspect::lint::text::plain;
use crate::inspect::lint::{Raw, RuleId};
use crate::model::document::TermEntry;
use crate::model::node::Node;

mod count;

use count::Base;

const DECIMAL: [&str; 5] = ["kB", "KB", "MB", "GB", "TB"];
const BINARY: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
/// The full names of the decimal units, as a term may be named, in either number.
const DECIMAL_NAMES: [&str; 4] = ["kilobyte", "megabyte", "gigabyte", "terabyte"];
/// The words after a unit that make the text after them its definition.
const DEFINING: [&str; 7] = ["=", ":", "is", "means", "equals", "denotes", "stands for"];
/// The words that may stand between the opening of a clause and the unit it defines.
const LEADERS: [&str; 5] = ["1", "one", "a", "an", "the"];
/// The marks after which a clause opens, beside the start of the text; a line break starts a
/// paragraph, a list item or a heading in the text shown.
const CLAUSE_MARKS: [char; 8] = ['\n', '.', '!', '?', ':', ';', ',', '('];

/// What one element's texts say about byte units.
#[derive(Default)]
struct Use {
    /// The decimal units quantities are stated in, each once, in the order first stated.
    decimal: Vec<&'static str>,
    binary: bool,
    /// The values the element's definitions give the decimal units.
    defines: Values,
}

/// The values definitions give the decimal units: bit k of `thousand` where one gives power k
/// 1000^k bytes, and of `kibi` where one gives it 1024^k bytes.
#[derive(Default, Clone, Copy)]
struct Values {
    thousand: u8,
    kibi: u8,
}

impl Values {
    fn give(&mut self, k: u32, base: Base) {
        match base {
            Base::Thousand => self.thousand |= bit(k),
            Base::Kibi => self.kibi |= bit(k),
        }
    }

    const fn join(&mut self, other: Self) {
        self.thousand |= other.thousand;
        self.kibi |= other.kibi;
    }

    /// The powers given one value, not both.
    const fn settled(self) -> u8 {
        self.thousand ^ self.kibi
    }

    /// Whether power `k` is given both values.
    const fn contradicts(self, k: u32) -> bool {
        self.thousand & self.kibi & bit(k) != 0
    }
}

impl Use {
    /// Reads `text` for quantities and, where it is in force, for definitions.
    fn read(&mut self, text: &str, in_force: bool) {
        // Every unit ends in `B`, and a full name holds `byte` or, in capitals, a `B`; most
        // prose holds neither, and is not given a Markdown parse.
        if text.contains('B') || text.contains("byte") {
            self.read_shown(&plain(text), in_force);
        }
    }

    /// Reads `shown`, a text as a Markdown reader shows it, as `read` does.
    fn read_shown(&mut self, shown: &str, in_force: bool) {
        let units = units(shown);
        for &(at, unit) in &units {
            if is_quantity(shown, at) {
                self.note(unit);
            }
        }
        if in_force {
            self.defines.join(definitions(shown, &units));
        }
    }

    /// A Quality Attribute's unit field, read as the text a Markdown reader shows: each byte unit
    /// in it, as in `MB/s`, is a quantity, and a count of bytes in it defines its unit.
    fn unit(&mut self, unit: &str) {
        let shown = plain(unit);
        let units = units(&shown);
        for &(_, unit) in &units {
            self.note(unit);
        }
        self.defines.join(definitions(&shown, &units));
    }

    /// A quantity in `unit`, binary or decimal.
    fn note(&mut self, unit: &'static str) {
        if BINARY.contains(&unit) {
            self.binary = true;
        } else if !self.decimal.contains(&unit) {
            self.decimal.push(unit);
        }
    }

    fn states_a_unit(&self) -> bool {
        self.binary || !self.decimal.is_empty()
    }
}

pub(super) fn check(context: &Context<'_>, out: &mut Vec<Raw>) {
    let document = context.document();
    let terms = (document.terms.iter()).map(|term| {
        let mut each = Use::default();
        let powers = term_powers(term);
        if powers == 0 {
            each.read(&term.definition, true);
        } else {
            let shown = plain(&term.definition);
            each.read_shown(&shown, true);
            each.defines.join(term_values(&shown, powers));
        }
        (term.id.key(), each)
    });
    let nodes = (context.items()).map(|item| (item.id.key(), node_use(item)));
    let decisions = (document.decisions.iter()).map(|decision| {
        let mut each = Use::default();
        for (text, in_force) in decision.texts() {
            each.read(text, in_force);
        }
        (decision.id.key(), each)
    });
    let mut uses: Vec<(Key, Use)> = Vec::new();
    let mut values = Values::default();
    // Every element is read, since a later definition can contradict an earlier one.
    for (key, each) in terms.chain(nodes).chain(decisions) {
        values.join(each.defines);
        if each.states_a_unit() {
            uses.push((key, each));
        }
    }
    let defined = values.settled();
    if !uses.iter().any(|(_, each)| each.binary) {
        return;
    }
    for (key, each) in &uses {
        let undefined = (each.decimal.iter()).find(|unit| defined & bit(symbol_power(unit)) == 0);
        if let Some(&unit) = undefined {
            // Another element where there is one, so that the finding points beyond itself.
            let binary = (uses.iter())
                .find(|(other, them)| them.binary && other != key)
                .map_or(*key, |(other, _)| *other);
            let k = symbol_power(unit);
            let lack = if values.contradicts(k) {
                format!("the document gives {unit} both 1000^{k} and 1024^{k} bytes")
            } else {
                format!("the document does not define {unit}")
            };
            let message = format!(
                "A quantity in a decimal byte unit stands beside quantities in binary byte \
                 units, as in {binary}, and {lack}."
            );
            out.push(Raw::new(RuleId::V2014, vec![*key], message).term(unit));
        }
    }
}

/// What a node's name or statement, body, target and required value say.
fn node_use(item: &Item<'_>) -> Use {
    let mut each = Use::default();
    each.read(&item.name(), true);
    if let Some(body) = item.body() {
        each.read(body, true);
    }
    match item.node {
        Node::QualityAttribute(quality) => {
            let target = &quality.target;
            each.unit(&target.unit);
            for text in [&target.metric, &target.scenario, &target.environment] {
                each.read(text, true);
            }
        }
        Node::Constraint(constraint) => {
            if let Some(binding) = &constraint.binding {
                each.read(&binding.required_value, true);
            }
        }
        _ => {}
    }
    each
}

/// The powers of the decimal units `term` is named after, by its name or an alias, as bits.
fn term_powers(term: &TermEntry) -> u8 {
    let names = std::iter::once(&term.name).chain(&term.aliases);
    (names.filter_map(|name| named_power(name))).fold(0, |powers, k| powers | bit(k))
}

/// The values that `shown`, the definition of a term named after the decimal units of `powers`,
/// gives those units as a count of bytes: one opening the definition, or after the unit's full
/// name and `of`, after at most one of `LEADERS` or `exactly`.
fn term_values(shown: &str, powers: u8) -> Values {
    let mut values = Values::default();
    let opening = shown.trim_start();
    let opening = (LEADERS.iter().chain(&["exactly"]))
        .find_map(|leader| after_word(opening, leader))
        .unwrap_or(opening);
    for k in (1..=4).filter(|&k| powers & bit(k) != 0) {
        if let Some(base) = count::given_base(opening, k).or_else(|| of_value(opening, k)) {
            values.give(k, base);
        }
    }
    values
}

/// The base of the value that `opening` gives a unit of power `k` after its full name and `of`,
/// as in `kilobyte of 1,000 bytes`.
fn of_value(opening: &str, k: u32) -> Option<Base> {
    let name = DECIMAL_NAMES.get(usize::try_from(k).ok()?.checked_sub(1)?)?;
    let rest = strip_prefix_ignoring_case(opening, name)?;
    let rest = strip_prefix_ignoring_case(rest, "s").unwrap_or(rest);
    if !rest.starts_with(is_space) {
        return None;
    }
    count::given_base(after_word(rest.trim_start_matches(is_space), "of")?, k)
}

/// `text` after `word`, matched in any case, where in-line space follows the word, with that
/// space skipped.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let after = strip_prefix_ignoring_case(text, word)?;
    after
        .starts_with(is_space)
        .then(|| after.trim_start_matches(is_space))
}

/// The bit of `Values` that stands for power `k`.
const fn bit(k: u32) -> u8 {
    1 << k
}

/// The power of the decimal unit a term's name is, by its symbol or its full name, in either
/// number: a lowercase `s` makes it plural, so that `MBs` is a unit and `KBS` an acronym.
fn named_power(name: &str) -> Option<u32> {
    let name = name.trim();
    let singular = name.strip_suffix('s').unwrap_or(name);
    let by_name = (DECIMAL_NAMES.iter()).position(|full| singular.eq_ignore_ascii_case(full));
    let k = by_name.map(|at| at + 1);
    DECIMAL
        .contains(&singular)
        .then(|| symbol_power(singular))
        .or_else(|| k.and_then(|k| u32::try_from(k).ok()))
}

/// The power k of a decimal unit's symbol: its value is 1000^k or 1024^k bytes.
fn symbol_power(unit: &str) -> u32 {
    match unit {
        "MB" => 2,
        "GB" => 3,
        "TB" => 4,
        _ => 1,
    }
}

/// Each unit in `text` that stands as a word of its own, or before `ps` as a rate per second
/// (`MBps`), with its byte offset. The text is scanned by hand, not by
/// `crate::base::text::token_ranges`, since `512MB` is one token there.
fn units(text: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for unit in DECIMAL.iter().chain(&BINARY) {
        for (at, _) in text.match_indices(unit) {
            let rest = &text[at + unit.len()..];
            let after = rest.strip_prefix("ps").unwrap_or(rest).chars().next();
            let before = text[..at].chars().next_back();
            if !after.is_some_and(is_word) && !before.is_some_and(char::is_alphabetic) {
                found.push((at, *unit));
            }
        }
    }
    found.sort_unstable();
    found
}

/// Whether `c` is a space within a line: any white space but a line break or separator (line
/// feed to carriage return, U+0085, U+2028, U+2029). The text shown ends each paragraph, list
/// item and heading with a line feed, and a separator ends a line as well.
fn is_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether the unit at `at` follows a number, with nothing, one space, one no-break space (wide
/// or narrow) or one hyphen between them, where the number lies outside a web address and comes
/// right after none of a letter, a digit or one of `_ / . - = ? & #`. A range such as `4-16 MB`
/// begins a quantity all the same where the number before the `-` ends in a digit and comes
/// after none of those, and a decimal such as `.5 MB` where the `.` comes after none of those.
fn is_quantity(text: &str, at: usize) -> bool {
    let (before, number) = number_before(&text[..at]);
    let range = before.strip_suffix('-').is_some_and(|rest| {
        let (earlier, first) = split_number(rest);
        first.ends_with(|c: char| c.is_ascii_digit()) && !blocked(earlier)
    });
    let decimal = before.strip_suffix('.').is_some_and(|rest| !blocked(rest));
    number.ends_with(|c: char| c.is_ascii_digit())
        && (range || decimal || !blocked(before))
        && !in_web_address(text, before.len())
}

/// `head`, the text before a unit, cut before the number that comes right before the unit, with
/// nothing, one space, one no-break space (wide or narrow) or one hyphen between them.
fn number_before(head: &str) -> (&str, &str) {
    let head = head
        .strip_suffix([' ', '\u{a0}', '\u{202f}', '-'])
        .unwrap_or(head);
    split_number(head)
}

/// `head` cut before the number that ends it: digits with commas and full stops between them,
/// starting on a digit. The number is empty where `head` ends on none.
fn split_number(head: &str) -> (&str, &str) {
    let run = head.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, ',' | '.'));
    let number = head[run.len()..].trim_start_matches([',', '.']);
    (&head[..head.len() - number.len()], number)
}

/// Whether a number right after `before` begins no quantity.
fn blocked(before: &str) -> bool {
    before.ends_with(|c: char| is_word(c) || "/.-=?&#".contains(c))
}

/// Whether the word around `at` is a web address.
fn in_web_address(text: &str, at: usize) -> bool {
    let start = (text[..at].char_indices().rev())
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(space, c)| space + c.len_utf8());
    let end = (text[at..].find(char::is_whitespace)).map_or(text.len(), |space| at + space);
    let word = &text[start..end];
    word.contains("://") || strip_prefix_ignoring_case(word, "www.").is_some()
}

/// The values `text`, whose units are `units`, gives decimal units by symbol or by full name as
/// a count of bytes: in parentheses right after the unit, where no number but `1` comes before
/// it, or after a defining word where the unit opens a clause.
fn definitions(text: &str, units: &[(usize, &'static str)]) -> Values {
    let symbols = (units.iter())
        .filter(|(_, unit)| DECIMAL.contains(unit))
        .map(|&(at, unit)| (at, at + unit.len(), symbol_power(unit)));
    let mut values = Values::default();
    for (start, end, k) in symbols.chain(full_names(text)) {
        let head = &text[..start];
        let rest = text[end..].trim_start_matches(is_space);
        let base = match rest.strip_prefix('(') {
            Some(inside) if unmultiplied(head) => {
                count::given_base(inside.trim_start_matches(is_space), k)
            }
            None if opens_clause(head) => defined_after_word(rest, k),
            _ => None,
        };
        if let Some(base) = base {
            values.give(k, base);
        }
    }
    values
}

/// Whether no number but `1` comes right before a unit after `head`, as `number_before` reads
/// one, so that neither `2 MB (2^20 bytes)` nor `.1 MB (10^6 bytes)` defines anything.
fn unmultiplied(head: &str) -> bool {
    let (before, number) = number_before(head);
    number.is_empty() || (number == "1" && !before.ends_with(['.', ',']))
}

/// Whether a unit after `head` opens a clause, alone or after one of `LEADERS`.
fn opens_clause(head: &str) -> bool {
    let head = head.trim_end_matches(is_space);
    let head = (LEADERS.iter())
        .find_map(|leader| {
            let cut = head.len().checked_sub(leader.len())?;
            let word = head.get(cut..)?;
            let rest = &head[..cut];
            let bounded = !rest.ends_with(|c: char| is_word(c) || matches!(c, '.' | ','));
            (word.eq_ignore_ascii_case(leader) && bounded).then_some(rest)
        })
        .unwrap_or(head);
    let head = head.trim_end_matches(is_space);
    head.is_empty() || head.ends_with(CLAUSE_MARKS)
}

/// Where each full name of a decimal unit in `text`, in either number and any case, starts and
/// ends, with the unit's power.
fn full_names(text: &str) -> Vec<(usize, usize, u32)> {
    let mut spans = Vec::new();
    for (at, _) in text.char_indices() {
        for (k, name) in (1..).zip(DECIMAL_NAMES) {
            let Some(after) = strip_prefix_ignoring_case(&text[at..], name) else {
                continue;
            };
            let after = strip_prefix_ignoring_case(after, "s").unwrap_or(after);
            let end = text.len() - after.len();
            let before = text[..at].chars().next_back();
            if !before.is_some_and(is_word) && !after.starts_with(is_word) {
                spans.push((at, end, k));
            }
        }
    }
    spans
}

/// The base of the value `rest`, the text after a unit of power `k`, gives it: a defining word,
/// then a count of bytes equal to the unit's value.
fn defined_after_word(rest: &str, k: u32) -> Option<Base> {
    DEFINING.iter().find_map(|word| {
        let after = strip_prefix_ignoring_case(rest, word)?;
        if !matches!(*word, "=" | ":") && !after.starts_with(is_space) {
            return None;
        }
        let after = after.trim_start_matches(is_space);
        let after = strip_prefix_ignoring_case(after, "exactly")
            .map_or(after, |rest| rest.trim_start_matches(is_space));
        count::given_base(after, k)
    })
}
