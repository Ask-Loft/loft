//! An index written by a test, as rust-analyzer writes one: documents that define symbols, with
//! their kinds and signatures, and occurrences that refer to them.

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

/// An index being written.
#[derive(Default)]
pub struct Written(Index);

impl Written {
    /// Defines `item` in the file `path` at `line`, counted from 1.
    #[must_use]
    pub fn define(mut self, path: &str, line: i32, item: &Item) -> Self {
        let document = self.document(path);
        document.occurrences.push(Occurrence {
            range: vec![line - 1, 4, 10],
            symbol: item.symbol.clone(),
            symbol_roles: SymbolRole::Definition as i32,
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

    /// Refers to `symbol` from the file `path`.
    #[must_use]
    pub fn refer(mut self, path: &str, symbol: &str) -> Self {
        self.document(path).occurrences.push(Occurrence {
            range: vec![0, 0, 1],
            symbol: symbol.to_owned(),
            ..Occurrence::default()
        });
        self
    }

    /// The index written.
    pub fn index(self) -> Index {
        self.0
    }

    /// The document of `path`, added if it is new.
    fn document(&mut self, path: &str) -> &mut Document {
        let at = self
            .0
            .documents
            .iter()
            .position(|document| document.relative_path == path)
            .unwrap_or_else(|| {
                self.0.documents.push(Document {
                    relative_path: path.to_owned(),
                    ..Document::default()
                });
                self.0.documents.len() - 1
            });
        &mut self.0.documents[at]
    }
}
