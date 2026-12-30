//! What the store tests that save documents share: converted v1 exports, and a scratch directory
//! whose `spec/` holds a lint configuration and a monitoring declaration, which the document does
//! not.

use loftspec::interop::convert::v1::convert;
use loftspec::interop::convert::v1::export::Export;
use loftspec::model::document::Document;

use crate::common::Scratch;

/// A lint configuration the document does not hold, which every save must leave alone.
pub const LINT_CONFIG: &str = "rules:\n  - rule: SH-002\n    enabled: false\n";

/// A monitoring declaration, which every save must leave alone as well.
pub const DECLARATION: &str = "sources:\n  - name: shelf\nevents:\n  - name: search\n";

/// The document a v1 export converts to.
pub fn converted(export: &str) -> Document {
    convert(&Export::from_json(export).unwrap())
        .unwrap()
        .document
}

/// A fresh directory whose `spec/` holds only [`LINT_CONFIG`] and [`DECLARATION`].
pub fn with_companions() -> Scratch {
    let scratch = Scratch::new();
    scratch.put("spec/lint.yaml", LINT_CONFIG);
    scratch.put("spec/berth.yaml", DECLARATION);
    scratch
}
