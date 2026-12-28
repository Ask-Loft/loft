//! The state view and the state root under each state view the Format defines (Roots): state
//! view 1 leaves the lint configuration out, and state view 2 adds the digest of `spec/lint.yaml`
//! where the tree holds it, so that a lock pins the configuration the linter reads with the tree.
//! Both hold the digest of the monitoring declaration, `spec/berth.yaml`, where the tree has one.

use serde_json::{Value, json};

use super::Roots;
use crate::FORMAT;
use crate::base::manifest::ALGORITHM;
use crate::canonical::{Digest, Domain, digest};
use crate::model::document::{Companions, DerivedFrom, Document};

/// A state view: what the state root of a document covers. A lock names the one its state root
/// was computed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateView {
    One,
    Two,
}

impl StateView {
    /// The highest state view this implementation computes.
    pub const HIGHEST: Self = Self::Two;

    /// The view's number, as a lock writes it.
    #[must_use]
    pub const fn number(self) -> u64 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }

    /// The state view a lock of a tree names: the highest where the tree holds
    /// `spec/lint.yaml`, whose text is `lint`, and state view 1 without the file, under which
    /// the state root is the same.
    #[must_use]
    pub const fn of(lint: Option<&str>) -> Self {
        if lint.is_some() {
            Self::HIGHEST
        } else {
            Self::One
        }
    }

    /// The view numbered `number`; none for a view this implementation does not compute.
    #[must_use]
    pub const fn from_number(number: u64) -> Option<Self> {
        match number {
            1 => Some(Self::One),
            2 => Some(Self::Two),
            _ => None,
        }
    }
}

/// The digest of a lint configuration: its whole text, as stored, as one JSON string, under
/// `loftspec/lint/1`. The reader refuses a configuration that is not UTF-8, so every one it
/// accepts has a text.
#[must_use]
pub fn lint_digest(lint: &str) -> Digest {
    digest(Domain::Lint, &lint)
}

/// The digest of a monitoring declaration: its whole text, as stored, as one JSON string, under
/// `loftspec/monitoring-declaration/1`.
#[must_use]
pub fn monitoring_digest(monitoring: &str) -> Digest {
    digest(Domain::Monitoring, &monitoring)
}

/// The state view under `view` of a document with the roots `roots`, given the texts of the files
/// its tree holds beside it. The monitoring declaration enters under every view, and the lint
/// configuration under state view 2 alone.
#[must_use]
pub fn state_view(
    document: &Document,
    roots: &Roots,
    view: StateView,
    companions: Companions<&str>,
) -> Value {
    // Taken apart whole, so that a file added to those beside the document must be placed here.
    let Companions { lint, monitoring } = companions;
    let mut fields = document_members(document, roots.content, roots.bindings, roots.extensions);
    if let Some(monitoring) = monitoring {
        fields.push(json!({ "monitoringDeclaration": monitoring_digest(monitoring) }));
    }
    if let (StateView::Two, Some(lint)) = (view, lint) {
        fields.push(json!({ "lintConfiguration": lint_digest(lint) }));
    }
    fields.extend(pins_member(roots.pins));
    Value::Array(fields)
}

/// The member that covers the pins of a tree's copies, last in the state view; none for a tree
/// without a copy, so that it keeps the state root it had before copies existed.
pub(super) fn pins_member(pins: Option<Digest>) -> Option<Value> {
    pins.map(|pins| json!({ "pins": pins }))
}

/// The state root under `view` of a document with the roots `roots`, given the texts of the files
/// its tree holds beside it. For a tree without either file it is `roots.state`, under every view.
#[must_use]
pub fn state_root(
    document: &Document,
    roots: &Roots,
    view: StateView,
    companions: Companions<&str>,
) -> Digest {
    digest(
        Domain::State,
        &state_view(document, roots, view, companions),
    )
}

/// The members of every state view that come from the document alone: format, algorithm, document
/// key, content root, binding root and the derived-from record (AC-62), then the extensions root
/// when there is one.
pub(super) fn document_members(
    document: &Document,
    content: Digest,
    bindings: Digest,
    extensions: Option<Digest>,
) -> Vec<Value> {
    let derived_from = document.derived_from.as_ref().map(
        |DerivedFrom {
             authored_state_id,
             content_address,
             publish_sequence,
         }| {
            json!({
                "authoredStateId": authored_state_id,
                "contentAddress": content_address,
                "publishSequence": publish_sequence,
            })
        },
    );
    let mut view = vec![
        json!(FORMAT),
        json!(ALGORITHM),
        json!(document.id),
        json!(content),
        json!(bindings),
        json!(derived_from),
    ];
    view.extend(extensions.map(|extensions| json!(extensions)));
    view
}
