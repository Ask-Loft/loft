//! The findings over the indexes: an exported item of a held crate that no code uses, apart from
//! the items a trait or a data type's shape gives their use. A reference uses its item unless it
//! lies within the item's own definition, in an implementation block of the item, or in a `use`
//! item, which only name it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::io::{self, Write};

use scip::symbol::{format_symbol, is_local_symbol, parse_symbol};
use scip::types::symbol_information::Kind;
use scip::types::{Document, Index, SymbolInformation, SymbolRole};

use crate::inert::{Inert, Position, within};

/// The crates whose exports the check leaves out: `loftspec` and `loftspec-store` are public
/// libraries whose exports others use, and `loft-cli` is a binary, whose unused items rustc
/// reports itself. Every other crate of the workspace is held, so a crate added later is too.
pub const EXEMPT: &[&str] = &["loftspec", "loftspec-store", "loft-cli"];

/// An exported item that no code uses: where it is defined, and its name.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// The file that defines the item, from the workspace's top directory.
    pub path: String,
    /// The line of the item's name, counted from 1.
    pub line: u32,
    /// The item's name.
    pub name: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path, self.line, self.name)
    }
}

/// An exported item of a held crate, and where it is defined.
struct Candidate<'a> {
    path: &'a str,
    name: &'a str,
    /// The line of its name, counted from 1.
    line: u32,
    /// The span of its whole definition, where the index gives it.
    span: Option<(Position, Position)>,
}

/// Each item that a crate other than those of `exempt` exports and no code of `indexes` uses, in
/// the order of the files and lines. `source` gives the text of a file of the workspace by its
/// path from the top directory.
#[must_use]
pub fn findings(
    indexes: &[Index],
    exempt: &[&str],
    source: impl Fn(&str) -> Option<String>,
) -> Vec<Finding> {
    let candidates = candidates(indexes, exempt);
    let used = used(indexes, &candidates, source);
    candidates
        .iter()
        .filter(|(symbol, _)| !used.contains(*symbol))
        .map(|(_, candidate)| Finding {
            path: candidate.path.to_owned(),
            line: candidate.line,
            name: candidate.name.to_owned(),
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Writes each finding on `out`, one for each line, and a closing line, and says whether there
/// was none.
///
/// # Errors
///
/// `out` cannot be written.
pub fn report(findings: &[Finding], out: &mut impl Write) -> io::Result<bool> {
    for finding in findings {
        writeln!(out, "{finding}")?;
    }
    if findings.is_empty() {
        writeln!(
            out,
            "unused-exports: no held crate exports an item that no code uses"
        )?;
    } else {
        writeln!(
            out,
            "unused-exports: {} exported items that no code uses; use or remove each",
            findings.len()
        )?;
    }
    Ok(findings.is_empty())
}

/// The exported items of the held crates, by symbol, apart from those set aside.
fn candidates<'a>(indexes: &'a [Index], exempt: &[&str]) -> HashMap<&'a str, Candidate<'a>> {
    let traits: HashSet<&str> = indexes.iter().flat_map(traits).collect();
    let mut candidates = HashMap::new();
    for document in indexes.iter().flat_map(|index| &index.documents) {
        if !holds(&document.relative_path, exempt) {
            continue;
        }
        for info in &document.symbols {
            if exported(info) && !set_aside(info, &traits) {
                candidates
                    .entry(info.symbol.as_str())
                    .or_insert_with(|| defined(document, info));
            }
        }
    }
    candidates
}

/// The candidates that some reference in `indexes` uses.
fn used<'a>(
    indexes: &'a [Index],
    candidates: &HashMap<&str, Candidate<'_>>,
    source: impl Fn(&str) -> Option<String>,
) -> HashSet<&'a str> {
    let mut used = HashSet::new();
    let mut parsed: HashMap<&str, Inert> = HashMap::new();
    for document in indexes.iter().flat_map(|index| &index.documents) {
        let path = document.relative_path.as_str();
        for occurrence in &document.occurrences {
            let symbol = occurrence.symbol.as_str();
            let Some(candidate) = candidates.get(symbol) else {
                continue;
            };
            if occurrence.symbol_roles & SymbolRole::Definition as i32 != 0 || used.contains(symbol)
            {
                continue;
            }
            let at = start(&occurrence.range);
            let own = path == candidate.path && candidate.span.is_some_and(|span| within(span, at));
            let inert = parsed
                .entry(path)
                .or_insert_with(|| Inert::of(&source(path).unwrap_or_default()));
            if !own && !inert.holds(candidate.name, at) {
                used.insert(symbol);
            }
        }
    }
    used
}

/// The symbols of the traits an index describes.
fn traits(index: &Index) -> impl Iterator<Item = &str> {
    index
        .documents
        .iter()
        .flat_map(|document| &document.symbols)
        .filter(|info| info.kind.enum_value() == Ok(Kind::Trait))
        .map(|info| info.symbol.as_str())
}

/// Whether `path` is a source of a held crate's own code: under `crates/<crate>/src/`, of a
/// crate not in `exempt`. A module of tests there exports nothing, so rustc reports its unused
/// items itself.
fn holds(path: &str, exempt: &[&str]) -> bool {
    let mut parts = path.split('/');
    let (Some("crates"), Some(name), Some("src")) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    !exempt.contains(&name)
}

/// Whether the item is exported: a global symbol whose signature opens with `pub `, as
/// rust-analyzer writes it for an item visible outside its crate.
fn exported(info: &SymbolInformation) -> bool {
    !is_local_symbol(&info.symbol)
        && info
            .signature_documentation
            .as_ref()
            .is_some_and(|signature| signature.text.trim_start().starts_with("pub "))
}

/// Whether the item is one a trait or a data type's shape gives its use: a field, an enum's
/// variant, or an item declared in a trait. A trait's implementation writes its methods without
/// `pub`, so [`exported`] leaves them out already.
fn set_aside(info: &SymbolInformation, traits: &HashSet<&str>) -> bool {
    matches!(info.kind.enum_value(), Ok(Kind::Field | Kind::EnumMember))
        || parent(&info.symbol).is_some_and(|parent| traits.contains(parent.as_str()))
}

/// The symbol that encloses `symbol`: the same symbol without its last descriptor.
fn parent(symbol: &str) -> Option<String> {
    let mut parsed = parse_symbol(symbol).ok()?;
    parsed.descriptors.pop()?;
    Some(format_symbol(parsed))
}

/// The candidate `info` defines in `document`: the line of the occurrence that defines it, and
/// the span of its whole definition.
fn defined<'a>(document: &'a Document, info: &'a SymbolInformation) -> Candidate<'a> {
    let definition = document.occurrences.iter().find(|occurrence| {
        occurrence.symbol == info.symbol
            && occurrence.symbol_roles & SymbolRole::Definition as i32 != 0
    });
    Candidate {
        path: &document.relative_path,
        name: &info.display_name,
        line: definition.map_or(0, |occurrence| start(&occurrence.range).0 + 1),
        span: definition.and_then(|occurrence| span(&occurrence.enclosing_range)),
    }
}

/// The start of an index's range: its first line and column.
fn start(range: &[i32]) -> Position {
    let at = |i: usize| range.get(i).map_or(0, |n| n.unsigned_abs());
    (at(0), at(1))
}

/// An index's range as a span: `[line, start, end]` on one line, or
/// `[start line, start, end line, end]`.
fn span(range: &[i32]) -> Option<(Position, Position)> {
    let n = |i: usize| range.get(i).map(|n| n.unsigned_abs());
    match range.len() {
        3 => Some(((n(0)?, n(1)?), (n(0)?, n(2)?))),
        4 => Some(((n(0)?, n(1)?), (n(2)?, n(3)?))),
        _ => None,
    }
}
