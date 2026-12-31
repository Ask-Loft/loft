//! The entry points a caller other than `loft` relies on (Library entry points), each named from
//! outside the crate by its public path, with the types it takes: versions, trees, bases and
//! documents held in memory, a repository state only as an option, and no path.

use std::num::NonZeroUsize;

use crate::common::text::DECLARATION;
use crate::common::{key, product};
use loftspec::change::edit::{self, Found, InsertRefused, Parent, Subtree};
use loftspec::change::publish::{self, Lock, Made, Publication, PublishedAt, ReadTree, RepoState};
use loftspec::codec::{Sites, read_declaration_sited};
use loftspec::compare::diff::{self, Comparison};
use loftspec::compare::review::{self, Page};
use loftspec::identity::Key;
use loftspec::ids::{DocumentId, FeatureId, NodeId};
use loftspec::inspect::check::{Against, lint_against};
use loftspec::inspect::lint::{LintConfig, Version};
use loftspec::model::document::{Companions, Document};

type Compare = fn(diff::Version<'_>, diff::Version<'_>) -> Result<Comparison, Vec<diff::Refusal>>;
type PageOf = fn(
    review::Version<'_>,
    Option<review::Version<'_>>,
    Option<NodeId>,
    usize,
    NonZeroUsize,
) -> Result<Page, review::Refused>;
type LintAgainst = fn(Version<'_>, Version<'_>, &LintConfig) -> Against;
type Publish = fn(
    ReadTree<'_>,
    Option<&RepoState>,
    Option<&Lock>,
    PublishedAt,
    Made,
) -> Result<Publication, publish::Refusal>;

type Find = fn(&Document, Key) -> Option<Found<'_>>;
type Detach = fn(&mut Document, NodeId) -> Result<Subtree, edit::Refusal>;
type Insert = fn(&mut Document, Parent, usize, Subtree) -> Result<(), InsertRefused>;
type Move = fn(&mut Document, NodeId, Parent, usize) -> Result<(), edit::Refusal>;

#[test]
fn each_entry_point_is_public_and_takes_only_what_is_held_in_memory() {
    let compare: Compare = diff::compare;
    let page: PageOf = review::page;
    let lint: LintAgainst = lint_against;
    let _: Publish = publish::publish;
    let find: Find = edit::find;
    let detach: Detach = edit::detach;
    let insert: Insert = edit::insert;
    let move_node: Move = edit::move_node;
    let document = Document::empty(DocumentId::new(key(0)));
    let version = || diff::Version {
        document: &document,
        companions: Companions::default(),
    };
    assert!(compare(version(), version()).is_ok());
    let none = Sites::default();
    let declaration = read_declaration_sited(DECLARATION.as_bytes()).unwrap();
    let version = Version {
        document: &document,
        sites: &none,
        monitoring: Some(&declaration),
    };
    let against = lint(version, version, &LintConfig::default());
    assert_eq!(against.findings, []);
    let tree = review::Version {
        document: &document,
        sites: &none,
    };
    assert!(page(tree, None, None, 1000, NonZeroUsize::MIN).is_ok());
    let unheld: NodeId = FeatureId::new(key(1)).into();
    assert_eq!(find(&document, key(1)), None);
    let mut edited = document.clone();
    assert_eq!(
        detach(&mut edited, unheld),
        Err(edit::Refusal::UnknownNode(unheld))
    );
    let refused = move_node(&mut edited, unheld, Parent::ROOT, 0);
    assert_eq!(refused, Err(edit::Refusal::UnknownNode(unheld)));
    let product = Subtree::new(product(key(2), "Shelf"));
    insert(&mut edited, Parent::ROOT, 0, product).unwrap();
    assert_eq!(edited.products.len(), 1);
}

type Validated = fn(&Document, &Sites) -> Vec<loftspec::inspect::check::Placed>;
type Linted = fn(
    &Document,
    &Sites,
    Companions<&[u8]>,
) -> Result<Vec<loftspec::inspect::lint::Finding>, Vec<loftspec::codec::ReadError>>;
type OfDocument = fn(
    &Document,
    Companions<&'static str>,
) -> Result<ReadTree<'static>, Vec<loftspec::codec::ReadError>>;

#[test]
fn each_entry_point_on_a_document_held_in_memory_is_public() {
    let validated: Validated = loftspec::inspect::check::validated;
    let linted: Linted = loftspec::inspect::check::linted;
    let of_document: OfDocument = ReadTree::of_document;
    let document = crate::common::small_document();
    let sites = loftspec::codec::sites(&document);
    assert_eq!(validated(&document, &sites), []);
    assert!(linted(&document, &sites, Companions::default()).is_ok());
    let tree = of_document(&document, Companions::default()).unwrap();
    assert_eq!(tree.sites(), &sites);
}

type ReadDeclaration =
    fn(&[u8]) -> Result<loftspec::base::monitoring::Declaration, loftspec::codec::ReadError>;

#[test]
fn reading_a_monitoring_declaration_is_public_and_takes_only_the_bytes_of_its_file() {
    let read: ReadDeclaration = loftspec::codec::read_declaration;
    let declaration = read(DECLARATION.as_bytes()).unwrap();
    assert_eq!(declaration.sources[0].name.as_str(), "shelf");
    assert_eq!(declaration.events[0].name.as_str(), "search");
    assert!(read(b"sources:\n  - name: shelf\n").is_err());
}

type Settle = fn(
    &Document,
    loftspec::model::conflict::ConflictId,
    &loftspec::change::settle::Settlement,
) -> Result<Document, loftspec::change::settle::SettleError>;
type Owner = fn(&loftspec::codec::Rec) -> Option<loftspec::model::conflict::ConflictOwner>;

#[test]
fn settling_a_conflict_and_the_owner_of_a_records_conflicts_are_public() {
    let settle: Settle = loftspec::change::settle::settle;
    let owner: Owner = loftspec::codec::conflict_owner;
    let document = crate::common::small_document();
    let unknown = loftspec::model::conflict::Conflict {
        owner: loftspec::model::conflict::ConflictOwner::Manifest,
        field: loftspec::model::conflict::FieldPath::new("publishBranch"),
        base: None,
        ours: None,
        theirs: None,
    }
    .id();
    let refused = settle(
        &document,
        unknown,
        &loftspec::change::settle::Settlement::Ours,
    );
    assert_eq!(
        refused,
        Err(loftspec::change::settle::SettleError::Unknown(unknown))
    );
    let manifest = loftspec::codec::Rec::new(loftspec::codec::schema::Kind::Manifest);
    assert_eq!(
        owner(&manifest),
        Some(loftspec::model::conflict::ConflictOwner::Manifest)
    );
}
