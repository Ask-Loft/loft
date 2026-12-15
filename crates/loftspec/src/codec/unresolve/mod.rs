//! A typed document as the record tree its files hold: each record at its path (RQ-21..RQ-25),
//! each edge in its source's record (RQ-168), and no derived value anywhere (RQ-29).

pub(super) mod one;
pub(super) mod parts;
pub(super) mod singles;

use std::collections::BTreeMap;

use super::files::node_files::{Under, node_files};
use super::files::{Content, Tree};
use super::record::{Rec, Val};
use super::schema::{Kind, field};
use crate::base::content::ext::Ext;
use crate::identity::Key;
use crate::ids::{ElementId, NodeId};
use crate::model::copy::Copy;
use crate::model::decision::Decision;
use crate::model::document::Document;
use crate::model::edge::Edge;
use crate::model::node::Node;
use crate::model::tree::{
    Component, Constraint, Criterion, Details, Feature, FeatureGroup, Interface, Product,
    QualityAttribute, Requirement, Section,
};
use crate::paths::Role;
use crate::slug::Slug;
use parts::{decision_fields, foreign_ref, node_ref, statement, target};
use singles::{category_record, labels, manifest, tag_record, term_record};

/// The record tree of a document.
#[must_use]
pub fn unresolve(document: &Document) -> Tree {
    let mut tree = unresolve_elements(document);
    put(
        &mut tree,
        Role::Manifest,
        Content::Record(manifest(document)),
    );
    put(&mut tree, Role::Labels, Content::Record(labels(document)));
    let tags = document.tags.iter().map(tag_record).collect();
    put(&mut tree, Role::Tags, Content::Registry(tags));
    let categories = document.categories.iter().map(category_record).collect();
    put(&mut tree, Role::Categories, Content::Registry(categories));
    // The term list is written only when it holds an entry, so that a tree written before it
    // existed is written unchanged.
    if !document.terms.is_empty() {
        let terms = document.terms.iter().map(term_record).collect();
        put(&mut tree, Role::Terms, Content::Registry(terms));
    }
    for copy in &document.copies {
        put(&mut tree, copy.role(), Content::Bytes(copy.bytes.clone()));
    }
    super::conflicts::attach(&mut tree, &document.conflicts);
    tree
}

/// The files of a document's nodes and decisions alone, without their conflicts.
pub(crate) fn unresolve_elements(document: &Document) -> Tree {
    let edges = Edges::of(&document.edges).across(&document.copies);
    let mut tree = Tree::default();
    let mut file = |role: Role, node: Node<'_>| {
        let record = match (&role, node) {
            (Role::Component { slug }, Node::Component(component)) => {
                let mut record = edges.component(component);
                record.kind = Kind::RootComponent;
                record.set_text(field::SLUG, slug.as_str());
                record
            }
            (_, Node::Product(product)) => edges.product(product),
            (_, Node::Feature(feature)) => edges.feature(feature),
            (_, Node::Interface(interface)) => edges.interface(interface),
            _ => unreachable!(
                "only a Product, a Feature, a root Component and an Interface have a file"
            ),
        };
        put(&mut tree, role, Content::Record(record));
    };
    for product in &document.products {
        node_files(Node::Product(product), None, &Under::Root, &mut file);
    }
    for root in &document.components {
        let node = Node::Component(&root.component);
        node_files(node, Some(&root.slug), &Under::Root, &mut file);
    }
    for interface in &document.interfaces {
        node_files(Node::Interface(interface), None, &Under::Root, &mut file);
    }
    for decision in &document.decisions {
        let role = Role::Decision {
            slug: decision.slug.to_string(),
        };
        put(&mut tree, role, Content::Record(edges.decision(decision)));
    }
    tree
}

/// The record tree of a document's bindings file alone.
pub(crate) fn unresolve_labels(document: &Document) -> Tree {
    let mut tree = Tree::default();
    put(&mut tree, Role::Labels, Content::Record(labels(document)));
    super::conflicts::attach(&mut tree, &document.conflicts);
    tree
}

fn put(tree: &mut Tree, role: Role, content: Content) {
    tree.files.insert(role.path(), (role, content));
}

pub(super) fn keys(items: impl IntoIterator<Item = Key>) -> Val {
    Val::List(items.into_iter().map(|key| Val::scalar(&key)).collect())
}

pub(super) fn records(items: impl IntoIterator<Item = Rec>) -> Val {
    Val::List(items.into_iter().map(Val::Record).collect())
}

/// Adds `target` to the targets `map` holds for `source`.
fn push(map: &mut BTreeMap<NodeId, Vec<Key>>, source: NodeId, target: Key) {
    map.entry(source).or_default().push(target);
}

/// The document's edges, indexed by the record that writes them.
pub(super) struct Edges {
    realizes: BTreeMap<NodeId, Vec<Key>>,
    scoped: BTreeMap<NodeId, Vec<Key>>,
    provides: BTreeMap<NodeId, Vec<Key>>,
    requires: BTreeMap<NodeId, Vec<Key>>,
    mentions: BTreeMap<ElementId, Vec<Key>>,
    subjects: BTreeMap<ElementId, Vec<Rec>>,
    /// The handle of the copy that holds each node of another document an edge names.
    foreign: BTreeMap<Key, Slug>,
    /// Whether a record is built without the nodes it holds, for its own record view.
    own: bool,
}

impl Edges {
    pub(super) fn of<'e>(all: impl IntoIterator<Item = &'e Edge>) -> Self {
        let mut edges = Self {
            realizes: BTreeMap::new(),
            scoped: BTreeMap::new(),
            provides: BTreeMap::new(),
            requires: BTreeMap::new(),
            mentions: BTreeMap::new(),
            subjects: BTreeMap::new(),
            foreign: BTreeMap::new(),
            own: false,
        };
        for edge in all {
            match *edge {
                Edge::Realizes { feature, component } => {
                    push(&mut edges.realizes, feature.into(), component.key());
                }
                Edge::ScopedTo { component, product } => {
                    push(&mut edges.scoped, component.into(), product.key());
                }
                Edge::Provides {
                    component,
                    interface,
                } => push(&mut edges.provides, component.into(), interface.key()),
                Edge::Requires {
                    component,
                    interface,
                } => push(&mut edges.requires, component.into(), interface.key()),
                Edge::Mentions { source, target } => {
                    edges.mentions.entry(source).or_default().push(target.key());
                }
                Edge::Subject {
                    decision,
                    subject,
                    role,
                } => {
                    let mut record = Rec::new(Kind::Subject);
                    record.set_text(field::ROLE, role.as_str());
                    record.set(field::NODE, node_ref(subject));
                    edges
                        .subjects
                        .entry(decision.into())
                        .or_default()
                        .push(record);
                }
            }
        }
        edges
    }

    /// These edges, writing each target that a node of one of `copies` is as a reference into
    /// another document.
    pub(super) fn across(mut self, copies: &[Copy]) -> Self {
        for copy in copies {
            let handle = &copy.handle;
            self.foreign
                .extend(copy.keys().into_iter().map(|key| (key, handle.clone())));
        }
        for subject in self.subjects.values_mut().flatten() {
            let named = subject.get(field::NODE).and_then(Val::text);
            let key = named.and_then(|text| Key::parse(text).ok());
            if let Some(handle) = key.and_then(|key| self.foreign.get(&key)) {
                let reference = foreign_ref(handle, key.expect("a parsed key"));
                subject.set(field::NODE, reference);
            }
        }
        self
    }

    /// The targets of one edge field: a key, or a reference into another document.
    fn refs(&self, targets: Vec<Key>) -> Val {
        let each = targets.into_iter().map(|key| match self.foreign.get(&key) {
            Some(handle) => foreign_ref(handle, key),
            None => Val::scalar(&key),
        });
        Val::List(each.collect())
    }

    /// Key, then the fields every node record shares, as each kind orders them.
    fn node(&self, kind: Kind, id: Option<NodeId>, name: Option<&str>, details: &Details) -> Rec {
        let mut record = Rec::new(kind);
        if let Some(id) = id {
            record.set_text(field::KEY, id.key().to_string());
        }
        if let Some(name) = name {
            record.set_text(field::NAME, name);
        }
        self.details(&mut record, id, details);
        record
    }

    /// These edges, building each record without the nodes it holds.
    pub(super) const fn own(mut self) -> Self {
        self.own = true;
        self
    }

    /// The records of the nodes a record holds; none where the record is built alone.
    fn nested(&self, items: impl IntoIterator<Item = Rec>) -> Val {
        if self.own {
            return Val::List(Vec::new());
        }
        records(items)
    }

    fn details(&self, record: &mut Rec, id: Option<NodeId>, details: &Details) {
        if let Some(body) = &details.body {
            record.set_text(field::BODY, body.as_str());
        }
        record.set(
            "tags",
            Val::List(details.tags.iter().map(Val::scalar).collect()),
        );
        self.mentions(record, id.map(ElementId::Node));
        set_ext(record, &details.ext);
        record.set(
            "sections",
            self.nested(details.sections.iter().map(|section| self.section(section))),
        );
    }

    fn mentions(&self, record: &mut Rec, id: Option<ElementId>) {
        let targets = id
            .and_then(|id| self.mentions.get(&id))
            .cloned()
            .unwrap_or_default();
        record.set(field::MENTIONS, self.refs(targets));
    }

    pub(super) fn section(&self, section: &Section) -> Rec {
        let id = section.id.map(NodeId::from);
        let mut record = Rec::new(Kind::Section);
        if let Some(id) = id {
            record.set_text(field::KEY, id.key().to_string());
        }
        record.set_text(field::NAME, section.name.as_str());
        record.set_text(field::BODY, section.body.as_str());
        self.mentions(&mut record, id.map(ElementId::Node));
        set_ext(&mut record, &section.ext);
        record.set(
            "sections",
            self.nested(section.sections.iter().map(|child| self.section(child))),
        );
        record
    }

    pub(super) fn product(&self, product: &Product) -> Rec {
        let mut record = self.node(
            Kind::Product,
            product.id.map(NodeId::from),
            Some(&product.name),
            &product.details,
        );
        record.set_text(field::SLUG, product.slug.to_string());
        let groups = product.feature_groups.iter().map(|group| self.group(group));
        record.set(field::FEATURE_GROUPS, self.nested(groups));
        record.set(
            field::CONSTRAINTS,
            self.nested(product.constraints.iter().map(|each| self.constraint(each))),
        );
        record
    }

    pub(super) fn group(&self, group: &FeatureGroup) -> Rec {
        let id = group.id.map(NodeId::from);
        let mut record = self.node(Kind::FeatureGroup, id, Some(&group.name), &group.details);
        record.set_text(field::SLUG, group.slug.to_string());
        let features = group.features.iter().filter_map(|feature| feature.id);
        let features = features.map(crate::ids::FeatureId::key);
        record.set(field::FEATURES, keys(features));
        let constraints = group.constraints.iter().map(|each| self.constraint(each));
        record.set(field::CONSTRAINTS, self.nested(constraints));
        let qualities = group
            .quality_attributes
            .iter()
            .map(|each| self.quality(each));
        record.set(field::QUALITY_ATTRIBUTES, self.nested(qualities));
        record
    }

    pub(super) fn feature(&self, feature: &Feature) -> Rec {
        let id = feature.id.map(NodeId::from);
        let mut record = self.node(Kind::Feature, id, Some(&feature.name), &feature.details);
        record.set_text(field::SLUG, feature.slug.to_string());
        let realizes = id
            .and_then(|id| self.realizes.get(&id))
            .cloned()
            .unwrap_or_default();
        record.set(field::REALIZES, keys(realizes));
        let requirements = feature.requirements.iter();
        let requirements = requirements.map(|requirement| self.requirement(requirement));
        record.set(field::REQUIREMENTS, self.nested(requirements));
        record.set(
            "qualityAttributes",
            self.nested(
                feature
                    .quality_attributes
                    .iter()
                    .map(|each| self.quality(each)),
            ),
        );
        record
    }

    pub(super) fn interface(&self, interface: &Interface) -> Rec {
        let id = interface.id.map(NodeId::from);
        let mut record = self.node(
            Kind::Interface,
            id,
            Some(&interface.name),
            &interface.details,
        );
        record.set_text(field::SLUG, interface.slug.to_string());
        let requirements = interface.requirements.iter();
        let requirements = requirements.map(|requirement| self.requirement(requirement));
        record.set(field::REQUIREMENTS, self.nested(requirements));
        let constraints = interface.constraints.iter();
        record.set(
            field::CONSTRAINTS,
            self.nested(constraints.map(|each| self.constraint(each))),
        );
        let qualities = interface.quality_attributes.iter();
        record.set(
            field::QUALITY_ATTRIBUTES,
            self.nested(qualities.map(|each| self.quality(each))),
        );
        record
    }

    pub(super) fn requirement(&self, requirement: &Requirement) -> Rec {
        let id = requirement.id.map(NodeId::from);
        let mut record = self.node(Kind::Requirement, id, None, &requirement.details);
        let written = Val::Record(statement(&requirement.statement));
        record.set(field::STATEMENT, written);
        let criteria = requirement.criteria.iter();
        record.set(
            field::CRITERIA,
            self.nested(criteria.map(|each| self.criterion(each))),
        );
        record
    }

    pub(super) fn criterion(&self, criterion: &Criterion) -> Rec {
        let id = criterion.id.map(NodeId::from);
        self.node(
            Kind::Criterion,
            id,
            Some(&criterion.name),
            &criterion.details,
        )
    }

    pub(super) fn component(&self, component: &Component) -> Rec {
        let id = component.id.map(NodeId::from);
        let mut record = self.node(
            Kind::Component,
            id,
            Some(&component.name),
            &component.details,
        );
        if let Some(boundary) = component.boundary {
            record.set_text(field::BOUNDARY, boundary.as_str());
        }
        let targets = |map: &BTreeMap<NodeId, Vec<Key>>| {
            id.and_then(|id| map.get(&id)).cloned().unwrap_or_default()
        };
        record.set(field::SCOPED_TO, keys(targets(&self.scoped)));
        record.set(field::PROVIDES, self.refs(targets(&self.provides)));
        record.set(field::REQUIRES, self.refs(targets(&self.requires)));
        record.set(
            "components",
            self.nested(
                component
                    .components
                    .iter()
                    .map(|child| self.component(child)),
            ),
        );
        record.set(
            "constraints",
            self.nested(
                component
                    .constraints
                    .iter()
                    .map(|each| self.constraint(each)),
            ),
        );
        record.set(
            "qualityAttributes",
            self.nested(
                component
                    .quality_attributes
                    .iter()
                    .map(|each| self.quality(each)),
            ),
        );
        record
    }

    pub(super) fn constraint(&self, constraint: &Constraint) -> Rec {
        let id = constraint.id.map(NodeId::from);
        let mut record = self.node(
            Kind::Constraint,
            id,
            Some(&constraint.name),
            &constraint.details,
        );
        if let Some(binding) = &constraint.binding {
            let mut nested = Rec::new(Kind::ConstraintBinding);
            nested.set_text(field::CATEGORY, binding.category.to_string());
            nested.set_text(field::REQUIRED_VALUE, binding.required_value.as_str());
            record.set(field::CONSTRAINT_BINDING, Val::Record(nested));
        }
        if let Some(kind) = constraint.conservation_kind {
            record.set_text(field::CONSERVATION_KIND, kind.as_str());
        }
        if let Some(fate) = constraint.verification_fate {
            record.set_text(field::VERIFICATION_FATE, fate.as_str());
        }
        record
    }

    pub(super) fn quality(&self, quality: &QualityAttribute) -> Rec {
        let id = quality.id.map(NodeId::from);
        let mut record = self.node(
            Kind::QualityAttribute,
            id,
            Some(&quality.name),
            &quality.details,
        );
        record.set_text(field::QA_KIND, quality.kind.as_str());
        record.set(field::QUALITY_TARGET, Val::Record(target(&quality.target)));
        if let Some(fate) = quality.verification_fate {
            record.set_text(field::VERIFICATION_FATE, fate.as_str());
        }
        record
    }

    pub(super) fn decision(&self, decision: &Decision) -> Rec {
        let mut record = decision_fields(decision);
        let subjects = self
            .subjects
            .get(&decision.id.into())
            .cloned()
            .unwrap_or_default();
        record.set(field::SUBJECTS, records(subjects));
        self.mentions(&mut record, Some(decision.id.into()));
        record
    }
}

/// Sets a record's `ext`, which an empty map leaves out.
fn set_ext(record: &mut Rec, ext: &Ext) {
    if !ext.is_empty() {
        record.set(
            field::EXT,
            Val::Ext {
                value: ext.clone(),
                position: record.position,
            },
        );
    }
}
