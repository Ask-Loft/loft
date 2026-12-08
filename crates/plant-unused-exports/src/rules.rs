//! The findings over an index: an exported item of a held crate that no occurrence refers to,
//! apart from the items a trait or a data type's shape gives their use.

use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::io::{self, Write};

use scip::symbol::{format_symbol, is_local_symbol, parse_symbol};
use scip::types::symbol_information::Kind;
use scip::types::{Document, Index, SymbolInformation, SymbolRole};

/// The crates whose exports the check leaves out: `loftspec` and `loftspec-store` are public
/// libraries whose exports others use, and `loft-cli` is a binary, whose unused items rustc
/// reports itself. Every other crate of the workspace is held, so a crate added later is too.
pub const EXEMPT: &[&str] = &["loftspec", "loftspec-store", "loft-cli"];

/// An exported item that no code refers to: where it is defined, and its name.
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

/// Each item that a crate other than those of `exempt` exports and no occurrence of `index`
/// refers to, in the order of the files and lines.
#[must_use]
pub fn findings(index: &Index, exempt: &[&str]) -> Vec<Finding> {
    let referred = referred(index);
    let traits = traits(index);
    let mut found = BTreeSet::new();
    for document in &index.documents {
        if !holds(&document.relative_path, exempt) {
            continue;
        }
        for info in &document.symbols {
            if exported(info)
                && !referred.contains(info.symbol.as_str())
                && !set_aside(info, &traits)
            {
                found.insert(Finding {
                    path: document.relative_path.clone(),
                    line: defined_at(document, &info.symbol),
                    name: info.display_name.clone(),
                });
            }
        }
    }
    found.into_iter().collect()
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

/// The symbols that some occurrence other than their definition names.
fn referred(index: &Index) -> HashSet<&str> {
    index
        .documents
        .iter()
        .flat_map(|document| &document.occurrences)
        .filter(|occurrence| occurrence.symbol_roles & SymbolRole::Definition as i32 == 0)
        .map(|occurrence| occurrence.symbol.as_str())
        .collect()
}

/// The symbols of the traits the index describes.
fn traits(index: &Index) -> HashSet<&str> {
    index
        .documents
        .iter()
        .flat_map(|document| &document.symbols)
        .filter(|info| info.kind.enum_value() == Ok(Kind::Trait))
        .map(|info| info.symbol.as_str())
        .collect()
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

/// The line, counted from 1, of the occurrence that defines `symbol` in `document`.
fn defined_at(document: &Document, symbol: &str) -> u32 {
    document
        .occurrences
        .iter()
        .find(|occurrence| {
            occurrence.symbol == symbol
                && occurrence.symbol_roles & SymbolRole::Definition as i32 != 0
        })
        .and_then(|occurrence| occurrence.range.first())
        .map_or(0, |line| line.unsigned_abs() + 1)
}
