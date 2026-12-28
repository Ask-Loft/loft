//! The publisher given no repository state, and the publish of a connected document (Repository
//! preconditions, Connected publication): only the preconditions that always apply refuse a
//! publish given no repository state; a connected document's publish not made as its remote
//! stops short of a lock, gives no label and is prepared on any branch; one made as its remote
//! allocates as any publish does; and each publish is based on the state its lock names.

use std::collections::BTreeSet;
use std::num::NonZeroU64;

use loftspec::canonical::Digest;
use loftspec::change::fmt::format;
use loftspec::change::publish::{
    Allocated, Base, Lock, Made, Operation, Publication, ReadTree, Refusal, RepoState, Stopped,
    publish,
};
use loftspec::codec;
use loftspec::codec::Files;
use loftspec::identity::LabelPrefix;
use loftspec::ids::{ConstraintId, DecisionId};
use loftspec::model::bindings::{Binding, LabelChange};
use loftspec::model::decision::NodeRef;
use loftspec::model::document::Document;
use loftspec::model::edge::{Edge, SubjectRole};
use loftspec::model::hash::{Roots, hash_document};

use crate::common::publishing::{at, clean_main, clean_on};
use crate::common::text::{declared, linted};
use crate::common::{key, label, small_document};

fn on(branch: Option<&str>) -> RepoState {
    RepoState {
        branch: branch.map(str::to_owned),
        modified: Vec::new(),
        stopped: None,
    }
}

fn run(
    files: &Files,
    repo: Option<&RepoState>,
    previous: Option<&Lock>,
    made: Made,
) -> Result<Publication, Refusal> {
    publish(
        ReadTree::read(files).unwrap(),
        repo,
        previous,
        at(1_000),
        made,
    )
}

/// The tree with what a publish wrote, and its lock.
fn applied(files: &Files, publication: Publication) -> (Files, Lock) {
    let Publication::Published {
        lock,
        files: written,
        ..
    } = publication
    else {
        panic!("the tree is published");
    };
    let mut files = files.clone();
    files.extend(written);
    (files, lock)
}

/// The small document marked connected, every node labeled by a publish made as its remote,
/// and that publish's lock.
fn connected() -> (Files, Lock) {
    let mut document = small_document();
    document.connected = true;
    let files = codec::write(&document);
    let made = run(&files, None, None, Made::AsRemote).unwrap();
    applied(&files, made)
}

fn allocated(publication: &Publication) -> Vec<Allocated> {
    match publication {
        Publication::Published { allocated, .. } => allocated.clone(),
        other => panic!("a publish that allocates: {other:?}"),
    }
}

/// The connected tree with a change that needs no label: the Product's body.
fn changed(files: &Files) -> Files {
    let mut document = codec::read(files).unwrap();
    document.products[0].details.body = Some("Changed.".to_owned());
    codec::write(&document)
}

#[test]
fn a_publish_given_no_repository_state_is_refused_on_no_branch_or_change() {
    let mut document = small_document();
    document.publish_branch = Some("release".to_owned());
    let publication = run(&codec::write(&document), None, None, Made::NotAsRemote);
    assert!(
        matches!(publication, Ok(Publication::Published { .. })),
        "{publication:?}"
    );
}

#[test]
fn a_validation_error_refuses_a_publish_given_no_repository_state() {
    let mut document = small_document();
    document.edges.push(Edge::Subject {
        decision: DecisionId::new(key(20)),
        subject: NodeRef::Former(label("AC-9")),
        role: SubjectRole::Affected,
    });
    let refused = run(&codec::write(&document), None, None, Made::NotAsRemote);
    assert!(matches!(refused, Err(Refusal::Invalid(_))), "{refused:?}");
}

#[test]
fn a_publish_given_no_repository_state_allocates_as_any_other_publish() {
    let files = codec::write(&small_document());
    let without = run(&files, None, None, Made::NotAsRemote).unwrap();
    let with = run(&files, Some(&clean_main()), None, Made::NotAsRemote).unwrap();
    assert_eq!(without, with);
    assert_ne!(allocated(&without), []);
}

/// The prepared publish a publication is; panics on any other.
fn prepared(publication: Result<Publication, Refusal>) -> (Document, Roots, Digest, Base) {
    match publication {
        Ok(Publication::Prepared {
            document,
            roots,
            state_root,
            base,
        }) => (*document, roots, state_root, base),
        other => panic!("a prepared publish: {other:?}"),
    }
}

#[test]
fn a_connected_documents_publish_not_made_as_its_remote_is_prepared_on_any_branch() {
    let (files, lock) = connected();
    let files = changed(&files);
    for branch in [Some("feature"), None] {
        prepared(run(
            &files,
            Some(&on(branch)),
            Some(&lock),
            Made::NotAsRemote,
        ));
    }
    let mut document = codec::read(&files).unwrap();
    document.publish_branch = Some("release".to_owned());
    let release = codec::write(&document);
    prepared(run(
        &release,
        Some(&clean_main()),
        Some(&lock),
        Made::NotAsRemote,
    ));
}

#[test]
fn a_connected_documents_publish_not_made_as_its_remote_stops_short_of_a_lock() {
    let (files, lock) = connected();
    let mut document = codec::read(&files).unwrap();
    document.bindings.unbind(ConstraintId::new(key(7)));
    let unlabeled = codec::write(&document);
    for repo in [None, Some(clean_main())] {
        let publication = run(&unlabeled, repo.as_ref(), Some(&lock), Made::NotAsRemote);
        let (tree, roots, state, base) = prepared(publication);
        let read = codec::read(&unlabeled).unwrap();
        assert_eq!(tree, read, "no label is given and no record is made");
        assert_eq!(roots, hash_document(&read).unwrap().roots);
        assert_eq!(state, roots.state);
        assert_eq!(base, Base::of(Some(&lock)));
    }
    let as_remote = run(&unlabeled, None, Some(&lock), Made::AsRemote).unwrap();
    let given = Allocated {
        label: label("CON-3"),
        element: ConstraintId::new(key(7)).into(),
    };
    assert_eq!(allocated(&as_remote), [given]);
}

#[test]
fn a_connected_documents_publish_not_made_as_its_remote_gives_the_state_root_of_its_whole_tree() {
    let lint = Some("rules:\n  - rule: SH-002\n    enabled: false\n");
    let monitoring = Some("sources:\n  - name: shelf\nevents:\n  - name: search\n");
    let (files, lock) = connected();
    let state = |lint, monitoring| {
        let files = declared(&linted(&files, lint), monitoring);
        let (_, _, state, _) = prepared(run(&files, None, Some(&lock), Made::NotAsRemote));
        assert_eq!(state, ReadTree::read(&files).unwrap().roots().unwrap().1);
        state
    };
    let states = [
        state(None, None),
        state(lint, None),
        state(None, monitoring),
        state(lint, monitoring),
    ];
    assert_eq!(states[0], lock.state_root);
    let distinct: BTreeSet<Digest> = states.into_iter().collect();
    assert_eq!(distinct.len(), 4);
}

#[test]
fn a_connected_documents_publish_not_made_as_its_remote_in_a_stopped_merge_is_refused() {
    let (files, lock) = connected();
    for operation in [Operation::Merge, Operation::Rebase] {
        let repo = RepoState {
            stopped: Some(Stopped {
                operation,
                branch: Some("main".to_owned()),
                head_lock: Some(lock.to_bytes()),
                other_lock: Some(lock.to_bytes()),
                unmerged: Vec::new(),
            }),
            ..clean_main()
        };
        let refused = run(&files, Some(&repo), Some(&lock), Made::NotAsRemote);
        assert_eq!(refused, Err(Refusal::Connected), "{operation:?}");
    }
}

#[test]
fn a_publish_made_as_the_remote_allocates_as_a_publish_of_a_document_not_connected() {
    let plain = codec::write(&small_document());
    let mut document = small_document();
    document.connected = true;
    let linked = codec::write(&document);
    let reference = allocated(&run(&plain, None, None, Made::NotAsRemote).unwrap());
    assert_eq!(
        allocated(&run(&plain, None, None, Made::AsRemote).unwrap()),
        reference
    );
    let as_remote = run(&linked, Some(&clean_on("feature")), None, Made::AsRemote);
    assert!(
        matches!(as_remote, Err(Refusal::Branch { .. })),
        "{as_remote:?}"
    );
    assert_eq!(
        allocated(&run(&linked, None, None, Made::AsRemote).unwrap()),
        reference
    );
}

#[test]
fn a_publish_made_as_the_remote_gives_back_a_departed_label() {
    let (files, lock) = connected();
    let mut document = codec::read(&files).unwrap();
    let constraint = ConstraintId::new(key(7));
    document
        .bindings
        .change(constraint, LabelChange::Depart)
        .unwrap();
    let departed = codec::write(&document);
    let (tree, ..) = prepared(run(&departed, None, Some(&lock), Made::NotAsRemote));
    assert!(
        tree.bindings
            .get(key(7))
            .is_some_and(|binding| binding.departed)
    );
    let Publication::Published { given_back, .. } =
        run(&departed, None, Some(&lock), Made::AsRemote).unwrap()
    else {
        panic!("the tree is published");
    };
    let back = Allocated {
        label: label("CON-1"),
        element: constraint.into(),
    };
    assert_eq!(given_back, [back]);
}

#[test]
fn a_publish_made_as_the_remote_advances_each_counter_to_the_next_unallocated_value() {
    let (files, lock) = connected();
    let mut document = codec::read(&files).unwrap();
    document.bindings.unbind(ConstraintId::new(key(7)));
    let unlabeled = codec::write(&document);
    let before = document.counters.next(LabelPrefix::Constraint).get();
    let publication = run(&unlabeled, None, Some(&lock), Made::AsRemote).unwrap();
    let (after, _) = applied(&unlabeled, publication);
    let published = codec::read(&after).unwrap();
    assert_eq!(
        published.counters.next(LabelPrefix::Constraint).get(),
        before + 1
    );
    for prefix in LabelPrefix::ALL {
        let labels = published.bindings.iter().flat_map(Binding::every_label);
        let highest = labels
            .filter(|label| label.prefix() == prefix)
            .map(|label| label.number().get())
            .max()
            .unwrap_or(0);
        assert_eq!(
            published.counters.next(prefix).get(),
            highest + 1,
            "{prefix:?}"
        );
    }
}

#[test]
fn a_publish_made_as_the_remote_marks_departed_the_binding_of_a_key_that_left() {
    let (files, lock) = connected();
    let mut document = codec::read(&files).unwrap();
    document.components[0].component.constraints.clear();
    // The reader refuses a live binding whose key no element carries, so the tree a publish
    // reads is formatted first, as `loft fmt` leaves it.
    let mut without = codec::write(&document);
    without.extend(format(&without).unwrap().changed);
    let publication = run(&without, None, Some(&lock), Made::AsRemote).unwrap();
    let (after, _) = applied(&without, publication);
    let published = codec::read(&after).unwrap();
    assert!(
        published
            .bindings
            .get(key(7))
            .is_some_and(|binding| binding.departed)
    );
    let binding = published
        .bindings
        .iter()
        .find(|b| b.element.key() == key(7));
    assert_eq!(binding.map(|binding| binding.label), Some(label("CON-1")));
}

#[test]
fn a_publish_is_based_on_the_publish_sequence_and_state_root_of_its_lock() {
    let (files, lock) = connected();
    let files = changed(&files);
    let behind = Lock {
        publish_sequence: NonZeroU64::new(5).unwrap(),
        state_root: "ab".repeat(32).parse::<Digest>().unwrap(),
        ..lock
    };
    let (.., base) = prepared(run(&files, None, Some(&behind), Made::NotAsRemote));
    let expected = Base {
        publish_sequence: 5,
        state_root: Some(behind.state_root),
    };
    assert_eq!(base, expected, "a lock behind the head refuses no publish");
    let Publication::Published { base, lock, .. } =
        run(&files, None, Some(&behind), Made::AsRemote).unwrap()
    else {
        panic!("a lock behind the head refuses no publish as the remote");
    };
    assert_eq!(base, expected);
    assert_eq!(lock.publish_sequence.get(), 6);
}

#[test]
fn a_connected_document_without_a_lock_is_based_on_sequence_0_and_no_state_root() {
    let mut document: Document = small_document();
    document.connected = true;
    let files = codec::write(&document);
    let Publication::Published { base, .. } = run(&files, None, None, Made::AsRemote).unwrap()
    else {
        panic!("the tree is published");
    };
    let none = Base {
        publish_sequence: 0,
        state_root: None,
    };
    assert_eq!(base, none);
    let (.., prepared_base) = prepared(run(&files, None, None, Made::NotAsRemote));
    assert_eq!(prepared_base, none);
}
