//! The checked tree as a typed document: Products in the manifest's order (RQ-175), root
//! Components and decisions in file-name order (RQ-209), Features in their group's order
//! (RQ-28), and every reference typed by the element whose key it names.

pub(super) mod copies;
pub(super) mod decisions;
pub(super) mod foreign;
pub(super) mod nodes;

use std::collections::BTreeMap;

use super::error::{Problem, ReadError};
use super::files::Tree;
use super::record::{Rec, Val};
use super::schema::{Kind, field};
use crate::base::names::{CategoryName, TagName};
use crate::base::yaml::Position;
use crate::canonical::Digest;
use crate::identity::{Key, Label, LabelPrefix};
use crate::ids::{
    AuthoredStateId, CategoryId, DecisionId, DocumentId, ElementId, NodeId, TagId, TermId,
};
use crate::model::decision::{NodeRef, StateKind};
use crate::model::document::{
    CategoryEntry, DerivedFrom, Document, OtherDocument, TagEntry, TermEntry,
};
use crate::model::edge::Edge;
use crate::paths::{CATEGORIES, LABELS, MANIFEST, Role, SpecPath, TAGS, TERMS};
use crate::slug::Slug;

/// Resolves a strictly read tree into a document.
///
/// # Errors
///
/// In each file, the first reference that names no element of the kind it needs; in the
/// bindings, each binding the model cannot hold.
pub fn resolve(tree: &Tree) -> Result<Document, Vec<ReadError>> {
    let manifest_path = SpecPath::new(MANIFEST);
    let manifest = tree
        .record(&manifest_path)
        .expect("a read tree has a manifest");
    let files = tree
        .records(|role| matches!(role, Role::Product { .. } | Role::Feature { .. }))
        .map(|(path, _, record)| (key(record, field::KEY), (path, record)))
        .collect();
    let mut resolver = Resolver {
        tree,
        index: index(tree),
        files,
        foreign: BTreeMap::new(),
        path: manifest_path,
        document: Document::empty(DocumentId::new(key(manifest, field::DOCUMENT_KEY))),
        errors: Vec::new(),
    };
    if let Err(error) = resolver.manifest(manifest) {
        resolver.errors.push(error);
    }
    let (copies, unread) = copies::copies(tree);
    resolver.errors.extend(unread);
    resolver.foreign = copies::foreign(&copies);
    resolver.document.copies = copies;
    resolver.registries();
    resolver.products(manifest);
    resolver.roots();
    resolver.interfaces();
    resolver.decisions();
    resolver.labels();
    let crossed = copies::crossing(tree, &resolver.document);
    resolver.errors.extend(crossed);
    resolver.document.conflicts = super::conflicts::collect(tree);
    if resolver.errors.is_empty() {
        Ok(resolver.document)
    } else {
        Err(resolver.errors)
    }
}

pub(super) struct Resolver<'t> {
    pub(super) tree: &'t Tree,
    /// The element each key names.
    pub(super) index: BTreeMap<Key, ElementId>,
    /// The Product and Feature files, by the key their record carries.
    pub(super) files: BTreeMap<Key, (&'t SpecPath, &'t Rec)>,
    /// The node of each copy, by its handle and key.
    pub(super) foreign: BTreeMap<(String, Key), NodeId>,
    /// The file being resolved, for errors.
    pub(super) path: SpecPath,
    pub(super) document: Document,
    /// The first error of each file, and each refused binding.
    errors: Vec<ReadError>,
}

/// Every node and decision of the tree, by key.
fn index(tree: &Tree) -> BTreeMap<Key, ElementId> {
    super::files::keyed_records(tree.records(|_| true).map(|(_, _, record)| record))
        .into_iter()
        .filter_map(|record| {
            let key = Key::parse(record.text(field::KEY)?).ok()?;
            let element = match (record.kind, record.kind.node_kind()) {
                (Kind::Decision, _) => ElementId::Decision(DecisionId::new(key)),
                (_, Some(kind)) => ElementId::Node(NodeId::new(kind, key)),
                _ => return None,
            };
            Some((key, element))
        })
        .collect()
}

/// The position of a term entry's name and of each of its aliases that hold no word.
fn blanks(entry: &Rec) -> Vec<(Position, &'static str)> {
    let name = entry.get(field::NAME).map(|name| (name, "term name"));
    let aliases = entry
        .list(field::ALIASES)
        .iter()
        .map(|alias| (alias, "alias"));
    name.into_iter()
        .chain(aliases)
        .filter_map(|(value, what)| match value {
            Val::Scalar { text, position } if text.trim().is_empty() => Some((*position, what)),
            _ => None,
        })
        .collect()
}

/// A checked key field.
pub(super) fn key(record: &Rec, field: &str) -> Key {
    Key::parse(record.text(field).expect("a checked key")).expect("a checked key")
}

/// A checked text field, or empty.
pub(super) fn text(record: &Rec, field: &str) -> String {
    record.text(field).unwrap_or_default().to_owned()
}

/// A checked enumerated field as its model value.
pub(super) fn checked<T>(parse: fn(&str) -> Option<T>, record: &Rec, field: &str) -> T {
    parse(record.text(field).unwrap_or_default()).expect("a value the schema checked")
}

/// An optional checked enumerated field as its model value.
pub(super) fn optional<T>(parse: fn(&str) -> Option<T>, record: &Rec, field: &str) -> Option<T> {
    record
        .text(field)
        .map(|text| parse(text).expect("a value the schema checked"))
}

pub(super) fn slug(record: &Rec) -> Slug {
    Slug::parse(record.text(field::SLUG).expect("a checked slug")).expect("a checked slug")
}

/// The tree a resolver of a copy reaches, which holds nothing: a copy's Interface lists no file.
static NO_TREE: Tree = Tree {
    files: BTreeMap::new(),
};

impl Resolver<'static> {
    /// A resolver of the Interface of a copy at `path`, which resolves no reference: the caller
    /// takes its edges out first.
    pub(super) fn foreign(path: &SpecPath) -> Self {
        Self {
            tree: &NO_TREE,
            index: BTreeMap::new(),
            files: BTreeMap::new(),
            foreign: BTreeMap::new(),
            path: path.clone(),
            document: Document::empty(DocumentId::new(Key::mint())),
            errors: Vec::new(),
        }
    }
}

impl<'t> Resolver<'t> {
    pub(super) fn fail(&self, position: Option<Position>, problem: String) -> ReadError {
        ReadError::at(&self.path, position, Problem::Model(problem))
    }

    /// The element a key field of `source` names, or the node of a copy a reference into
    /// another document names.
    pub(super) fn element(&self, value: &Val, source: ElementId) -> Result<ElementId, ReadError> {
        if let Val::Record(foreign) = value {
            return self.foreign_node(foreign, source).map(ElementId::Node);
        }
        self.held(value)
    }

    /// The element of the document that a key field names.
    fn held(&self, value: &Val) -> Result<ElementId, ReadError> {
        let text = value.text().unwrap_or_default();
        Key::parse(text)
            .ok()
            .and_then(|key| self.index.get(&key).copied())
            .ok_or_else(|| {
                self.fail(
                    value.position(),
                    format!("no element carries the key {text}"),
                )
            })
    }

    /// The node a key field of `source` names, of the kind `want` says.
    pub(super) fn node<T>(
        &self,
        value: &Val,
        source: ElementId,
        want: fn(NodeId) -> Option<T>,
    ) -> Result<T, ReadError> {
        match self.element(value, source)? {
            ElementId::Node(node) => want(node),
            ElementId::Decision(_) => None,
        }
        .ok_or_else(|| {
            self.fail(
                value.position(),
                "the key names an element of another kind".to_owned(),
            )
        })
    }

    /// A node reference of `source`: a held node's key, or a former label (AC-809).
    pub(super) fn node_ref(&self, value: &Val, source: ElementId) -> Result<NodeRef, ReadError> {
        match value {
            Val::Record(former) if former.kind == Kind::FormerLabel => {
                let label = Label::parse(former.text(field::FORMER_LABEL).unwrap_or_default())
                    .map_err(|error| self.fail(Some(former.position), error.to_string()))?;
                Ok(NodeRef::Former(label))
            }
            _ => self.node(value, source, Some).map(NodeRef::Held),
        }
    }

    /// The `mentions` edges a record lists, from `source`.
    pub(super) fn mentions(&mut self, record: &Rec, source: ElementId) -> Result<(), ReadError> {
        for target in record.list(field::MENTIONS) {
            let target = self.element(target, source)?;
            self.document.edges.push(Edge::Mentions { source, target });
        }
        Ok(())
    }

    fn manifest(&mut self, manifest: &Rec) -> Result<(), ReadError> {
        self.document.publish_branch = manifest.text(field::PUBLISH_BRANCH).map(str::to_owned);
        self.document.connected = manifest.get(field::CONNECTED).is_some();
        if let Some(remote) = manifest.get(field::REMOTE) {
            if !self.document.connected {
                let problem = "`remote` names a remote only beside `connected: true`".to_owned();
                return Err(self.fail(remote.position(), problem));
            }
            self.document.remote = remote.text().map(str::to_owned);
        }
        self.documents(manifest)?;
        if let Some(source) = manifest.record(field::DERIVED_FROM) {
            let address = text(source, field::CONTENT_ADDRESS);
            self.document.derived_from = Some(DerivedFrom {
                authored_state_id: AuthoredStateId::new(key(source, field::AUTHORED_STATE_ID)),
                content_address: address
                    .parse::<Digest>()
                    .map_err(|error| self.fail(Some(source.position), error.to_string()))?,
                publish_sequence: text(source, field::PUBLISH_SEQUENCE).parse().unwrap_or(1),
            });
        }
        Ok(())
    }

    /// The manifest's other documents: only beside `connected: true`, each handle and key once,
    /// and never the document's own key.
    fn documents(&mut self, manifest: &Rec) -> Result<(), ReadError> {
        let Some(listed) = manifest.get(field::DOCUMENTS) else {
            return Ok(());
        };
        if !self.document.connected {
            let at = manifest
                .records(field::DOCUMENTS)
                .next()
                .map(|entry| entry.position);
            let problem = "`documents` lists other documents only beside `connected: true`: \
                           only a connected document links to other documents"
                .to_owned();
            return Err(self.fail(at.or(listed.position()), problem));
        }
        for entry in manifest.records(field::DOCUMENTS) {
            let other = OtherDocument {
                handle: Slug::parse(&text(entry, field::HANDLE)).expect("a checked slug"),
                key: DocumentId::new(key(entry, field::KEY)),
                remote: text(entry, field::REMOTE),
            };
            let listed = &self.document.documents;
            let problem = if other.key == self.document.id {
                Some(format!(
                    "the entry names the document's own key {}: a document does not link to itself",
                    other.key
                ))
            } else if listed.iter().any(|seen| seen.handle == other.handle) {
                Some(format!("a second entry has the handle {}", other.handle))
            } else if listed.iter().any(|seen| seen.key == other.key) {
                Some(format!("a second entry has the key {}", other.key))
            } else {
                None
            };
            if let Some(problem) = problem {
                return Err(self.fail(Some(entry.position), problem));
            }
            self.document.documents.push(other);
        }
        Ok(())
    }

    fn registries(&mut self) {
        for entry in self.tree.registry(TAGS) {
            self.document.tags.push(TagEntry {
                id: TagId::new(key(entry, field::KEY)),
                name: TagName::parse(&text(entry, field::NAME)).expect("a checked tag name"),
                definition: text(entry, field::DEFINITION),
            });
        }
        for entry in self.tree.registry(CATEGORIES) {
            self.document.categories.push(CategoryEntry {
                id: CategoryId::new(key(entry, field::KEY)),
                name: CategoryName::parse(&text(entry, field::NAME)).expect("a checked name"),
                definition: text(entry, field::DEFINITION),
            });
        }
        self.terms();
    }

    /// The term list, each name and alias required to hold a word.
    fn terms(&mut self) {
        let path = std::mem::replace(&mut self.path, SpecPath::new(TERMS));
        for entry in self.tree.registry(TERMS) {
            for (position, what) in blanks(entry) {
                let error = self.fail(Some(position), format!("a blank {what}"));
                self.errors.push(error);
            }
            let aliases = entry.list(field::ALIASES).iter().filter_map(Val::text);
            self.document.terms.push(TermEntry {
                id: TermId::new(key(entry, field::KEY)),
                name: text(entry, field::NAME),
                definition: text(entry, field::DEFINITION),
                aliases: aliases.map(str::to_owned).collect(),
            });
        }
        self.path = path;
    }

    /// The file a listed key names; a read tree has one for every listed key (AC-99, AC-699).
    pub(super) fn listed_file(&mut self, listed: &Val) -> &'t Rec {
        let key = Key::parse(listed.text().unwrap_or_default()).expect("a checked key");
        let (path, record) = self.files[&key];
        self.path = path.clone();
        record
    }

    /// Keeps a resolved value, or records its error and goes on to the next file.
    fn keep<T>(&mut self, resolved: Result<T, ReadError>) -> Option<T> {
        resolved.map_err(|error| self.errors.push(error)).ok()
    }

    fn products(&mut self, manifest: &Rec) {
        for listed in manifest.list(field::PRODUCTS) {
            let record = self.listed_file(listed);
            let product = self.product(record);
            if let Some(product) = self.keep(product) {
                self.document.products.push(product);
            }
        }
    }

    fn roots(&mut self) {
        let tree = self.tree;
        for (path, _, record) in tree.records(|role| matches!(role, Role::Component { .. })) {
            self.path = path.clone();
            let root = self.root_component(record);
            if let Some(root) = self.keep(root) {
                self.document.components.push(root);
            }
        }
    }

    fn interfaces(&mut self) {
        let tree = self.tree;
        for (path, _, record) in tree.records(|role| matches!(role, Role::Interface { .. })) {
            self.path = path.clone();
            let interface = self.interface(record);
            if let Some(interface) = self.keep(interface) {
                self.document.interfaces.push(interface);
            }
        }
    }

    fn decisions(&mut self) {
        let tree = self.tree;
        for (path, _, record) in tree.records(|role| matches!(role, Role::Decision { .. })) {
            self.path = path.clone();
            let decision = self.decision(record);
            if let Some(decision) = self.keep(decision) {
                self.document.decisions.push(decision);
            }
        }
    }

    fn labels(&mut self) {
        self.path = SpecPath::new(LABELS);
        let Some(labels) = self.tree.record(&self.path) else {
            return;
        };
        if let Some(counters) = labels.record(field::COUNTERS) {
            let values = counters.fields.iter().filter_map(|(prefix, value)| {
                Some((LabelPrefix::parse(prefix)?, value.text()?.parse().ok()?))
            });
            for (prefix, next) in values {
                self.document.counters.set(prefix, next);
            }
        }
        for binding in labels.list(field::BINDINGS) {
            if let Val::Record(binding) = binding {
                let bound = self.binding(binding);
                self.keep(bound);
            }
        }
    }

    fn binding(&mut self, binding: &Rec) -> Result<(), ReadError> {
        let label = Label::parse(&text(binding, field::LABEL)).expect("a checked label");
        let departed = binding.get(field::DEPARTED).is_some();
        // A departed binding may name a key no element carries; its label gives its kind.
        let element = match self.index.get(&key(binding, field::KEY)) {
            Some(element) if departed => *element,
            None if departed => ElementId::labeled(label.prefix(), key(binding, field::KEY)),
            _ => self.held(binding.get(field::KEY).expect("a checked key"))?,
        };
        let fail = |error: crate::model::bindings::BindingError| {
            ReadError::at(
                &self.path,
                Some(binding.position),
                Problem::Model(error.to_string()),
            )
        };
        let labels = |name: &str| {
            let labels = binding.list(name).iter();
            labels
                .map(|each| Label::parse(each.text().unwrap_or_default()).expect("a checked label"))
        };
        let history = binding.text(field::PUBLISHED_HISTORY);
        let recorded = crate::model::bindings::Binding {
            element,
            label,
            departed,
            aliases: labels(field::ALIASES).collect(),
            withdrawn: labels(field::WITHDRAWN).collect(),
            published_state: binding
                .text(field::PUBLISHED_STATE)
                .and_then(StateKind::parse),
            published_history: history.map(|text| text.parse().expect("a checked digest")),
        };
        self.document.bindings.record(recorded).map_err(fail)
    }
}
