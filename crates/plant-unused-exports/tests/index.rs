//! An index written by a test, as rust-analyzer writes one: documents that define symbols, with
//! their kinds, signatures and spans, occurrences that refer to them, and the text of the files
//! the references lie in.

use std::collections::HashMap;

use plant_unused_exports::{Finding, findings};
use protobuf::Message;
use scip::types::symbol_information::Kind;
use scip::types::{Document, Index, Occurrence, Signature, SymbolInformation, SymbolRole};

/// The symbol rust-analyzer gives the item `descriptors` of `krate`.
pub fn symbol(krate: &str, descriptors: &str) -> String {
    format!("rust-analyzer cargo {krate} 1.0.0 {descriptors}")
}

/// An item of the index: its symbol, its kind and its signature, its name the last identifier of
/// its symbol, as rust-analyzer names it.
pub struct Item {
    symbol: String,
    kind: Kind,
    signature: String,
    name: String,
}

/// The item `descriptors` of `krate`, of `kind`, written as `signature`.
pub fn item(krate: &str, descriptors: &str, kind: Kind, signature: &str) -> Item {
    let name = descriptors
        .trim_end_matches(['(', ')', '.', '#'])
        .rsplit(['#', ']', '/'])
        .next()
        .unwrap_or_default()
        .to_owned();
    Item {
        symbol: symbol(krate, descriptors),
        kind,
        signature: signature.to_owned(),
        name,
    }
}

/// An exported function `name` of `krate`.
pub fn function(krate: &str, name: &str) -> Item {
    item(
        krate,
        &format!("{name}()."),
        Kind::Function,
        &format!("pub fn {name}()"),
    )
}

/// An index being written, with the text of its files.
#[derive(Default)]
pub struct Written {
    index: Index,
    sources: HashMap<String, String>,
}

impl Written {
    /// Defines `item` in the file `path` at `line`, counted from 1.
    #[must_use]
    pub fn define(mut self, path: &str, line: i32, item: &Item) -> Self {
        let document = self.document(path);
        document.occurrences.push(Occurrence {
            range: vec![line - 1, 4, 10],
            symbol: item.symbol.clone(),
            symbol_roles: SymbolRole::Definition as i32,
            enclosing_range: vec![line - 1, 0, line, 0],
            ..Occurrence::default()
        });
        document.symbols.push(SymbolInformation {
            symbol: item.symbol.clone(),
            kind: item.kind.into(),
            display_name: item.name.clone(),
            signature_documentation: Some(Signature {
                text: item.signature.clone(),
                ..Signature::default()
            })
            .into(),
            ..SymbolInformation::default()
        });
        self
    }

    /// Refers to `symbol` from the file `path`, at its start.
    #[must_use]
    pub fn refer(self, path: &str, symbol: &str) -> Self {
        self.refer_at(path, (1, 0), symbol)
    }

    /// Refers to `symbol` from the file `path` at `line`, counted from 1, and `column`, from 0.
    #[must_use]
    pub fn refer_at(mut self, path: &str, (line, column): (i32, i32), symbol: &str) -> Self {
        self.document(path).occurrences.push(Occurrence {
            range: vec![line - 1, column, column + 1],
            symbol: symbol.to_owned(),
            ..Occurrence::default()
        });
        self
    }

    /// Gives the file `path` the text `text`.
    #[must_use]
    pub fn source(mut self, path: &str, text: &str) -> Self {
        self.sources.insert(path.to_owned(), text.to_owned());
        self
    }

    /// The findings over the index written and its files, with `exempt` left out.
    pub fn findings(self, exempt: &[&str]) -> Vec<Finding> {
        findings_across(vec![self], exempt)
    }

    /// The index written, in the bytes of the file rust-analyzer writes.
    pub fn bytes(&self) -> Vec<u8> {
        self.index.write_to_bytes().unwrap()
    }

    /// The document of `path`, added if it is new.
    fn document(&mut self, path: &str) -> &mut Document {
        let documents = &mut self.index.documents;
        let at = documents
            .iter()
            .position(|document| document.relative_path == path)
            .unwrap_or_else(|| {
                documents.push(Document {
                    relative_path: path.to_owned(),
                    ..Document::default()
                });
                documents.len() - 1
            });
        &mut documents[at]
    }
}

/// The findings over indexes written of one workspace, one for each platform, and their files,
/// with `exempt` left out.
pub fn findings_across(platforms: Vec<Written>, exempt: &[&str]) -> Vec<Finding> {
    let mut sources = HashMap::new();
    let mut indexes = Vec::new();
    for platform in platforms {
        sources.extend(platform.sources);
        indexes.push(platform.index);
    }
    findings(&indexes, exempt, |path| sources.get(path).cloned())
}
