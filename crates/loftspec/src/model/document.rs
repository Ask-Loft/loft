//! A whole document (CMP-2): the Products in the manifest's order, the root Components, the
//! typed edges, the two registries, the term list, the decisions, the bindings and the record of
//! a v1 source.

use super::conflict::Conflict;
use super::copy::Copy;
use super::edge::Edge;

use super::bindings::Bindings;
use super::counters::Counters;
use super::decision::Decision;
use super::node::Node;
use super::tree::{Interface, Product, RootComponent};
use crate::base::names::{CategoryName, TagName};
use crate::canonical::Digest;
use crate::ids::{AuthoredStateId, CategoryId, DocumentId, TagId, TermId};
use crate::paths::{LINT, MONITORING};
use crate::slug::Slug;

/// An entry of the tag registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagEntry {
    pub id: TagId,
    pub name: TagName,
    pub definition: String,
}

/// An entry of the constraint category registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryEntry {
    pub id: CategoryId,
    pub name: CategoryName,
    pub definition: String,
}

/// An entry of the term list: the name the document uses for a concept, its definition, and the
/// other names it should not use for it. A term's name is prose, not a reference, so it is text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermEntry {
    pub id: TermId,
    pub name: String,
    pub definition: String,
    /// The aliases, sorted in UTF-8 byte order.
    pub aliases: Vec<String>,
}

/// The v1 Authored State a converted document was derived from: carried in the manifest and
/// copied into every lock (RQ-17, RQ-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedFrom {
    pub authored_state_id: AuthoredStateId,
    pub content_address: Digest,
    pub publish_sequence: u64,
}

/// Another connected document whose Interfaces a connected document links to: an entry of the
/// manifest's `documents`, under a handle of the document's own choosing. None of it enters a
/// root, since every root names the other document by its key, and never by its handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherDocument {
    pub handle: Slug,
    pub key: DocumentId,
    /// The address of the other document's remote.
    pub remote: String,
}

/// What a tree holds beside its document, in files of their own that no record of the document
/// names: each file's content, none for a tree without the file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Companions<T> {
    /// The lint configuration, `spec/lint.yaml`.
    pub lint: Option<T>,
    /// The monitoring declaration, `spec/berth.yaml`.
    pub monitoring: Option<T>,
}

impl<T> Companions<T> {
    /// Each file's name under `spec/`, with its content.
    pub(crate) fn by_name(self) -> [(&'static str, Option<T>); 2] {
        // Taken apart whole, so that a file added to those beside the document must be named here.
        let Self { lint, monitoring } = self;
        [(LINT, lint), (MONITORING, monitoring)]
    }
}

/// A whole document. Products are in the manifest's order (AC-241); root Components, edges,
/// registry entries and decisions are in no meaningful order. The publish branch is named only
/// when it is not `main` (AC-276). A connected document publishes through its remote; the mark
/// enters no root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: DocumentId,
    pub products: Vec<Product>,
    pub components: Vec<RootComponent>,
    /// The Interfaces, each written to its own file; in no meaningful order.
    pub interfaces: Vec<Interface>,
    pub edges: Vec<Edge>,
    pub tags: Vec<TagEntry>,
    pub categories: Vec<CategoryEntry>,
    /// The term list; empty for a tree without `spec/terms.yaml`.
    pub terms: Vec<TermEntry>,
    pub decisions: Vec<Decision>,
    pub bindings: Bindings,
    pub counters: Counters,
    pub derived_from: Option<DerivedFrom>,
    pub publish_branch: Option<String>,
    pub connected: bool,
    /// The address of a connected document's remote, which the manifest names as `remote` and
    /// which enters no root.
    pub remote: Option<String>,
    /// The other documents a connected document links to, in no meaningful order; the writer
    /// sorts them by handle.
    pub documents: Vec<OtherDocument>,
    /// The copies of other documents' Interfaces, in no meaningful order. Their nodes are no
    /// nodes of the document: no walk of it visits them.
    pub copies: Vec<Copy>,
    /// The merge conflicts the tree holds, which the validator reports until removed (RQ-126).
    pub conflicts: Vec<Conflict>,
}

impl Document {
    /// An empty document with the given document key.
    #[must_use]
    pub fn empty(id: DocumentId) -> Self {
        Self {
            id,
            products: Vec::new(),
            components: Vec::new(),
            interfaces: Vec::new(),
            edges: Vec::new(),
            tags: Vec::new(),
            categories: Vec::new(),
            terms: Vec::new(),
            decisions: Vec::new(),
            bindings: Bindings::default(),
            counters: Counters::default(),
            derived_from: None,
            publish_branch: None,
            connected: false,
            remote: None,
            documents: Vec::new(),
            copies: Vec::new(),
            conflicts: Vec::new(),
        }
    }

    /// The Products in the manifest's order, then the root Components, then the Interfaces.
    pub fn root_nodes(&self) -> impl Iterator<Item = Node<'_>> {
        let components = self
            .components
            .iter()
            .map(|root| Node::Component(&root.component));
        let interfaces = self.interfaces.iter().map(Node::Interface);
        self.products
            .iter()
            .map(Node::Product)
            .chain(components)
            .chain(interfaces)
    }

    /// Visits every node of the document, parents before children.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(Node<'a>)) {
        for root in self.root_nodes() {
            root.walk(visit);
        }
    }
}
