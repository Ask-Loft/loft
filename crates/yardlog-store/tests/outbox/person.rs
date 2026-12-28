//! A version that an Act of the person wrote names them, so no entry holds it: a write puts none,
//! and what Yard Log holds to send leaves it out without a word.

use serde_json::json;
use yardlog::Actor;
use yardlog::log::Version;
use yardlog::record::keys::VersionKey;
use yardlog_store::YardStore;

use super::history::history;
use super::{connected_store, entries};
use crate::common::{Failed, Tree, read, write};

/// Writes the note `n1` again with an Act of the person, as an Assembly that goes back to Build
/// writes its tasks, and gives how many entries the write put and what it warned of.
fn written_again_by_the_person(store: &YardStore) -> (usize, Option<String>) {
    let updated = store.update(|current| {
        let mut log = current.unwrap();
        let block = &mut log.stages[0].blocks[0];
        let mut again: Version = block.current().clone();
        again.key = VersionKey::mint();
        again.act.actor = Actor::Person {
            name: "Ada Reader".to_owned(),
            email: "ada@example.com".to_owned(),
        };
        block.versions.push(again);
        Ok::<_, Failed>((log, ()))
    });
    let updated = updated.unwrap_or_else(|error| panic!("{error:?}"));
    (updated.outboxed, updated.unsent)
}

#[test]
fn a_version_an_act_of_the_person_wrote_puts_no_entry_and_no_warning_and_is_not_named_as_left_out()
{
    let tree = Tree::new();
    let store = connected_store(&tree);
    write(
        &store,
        &json!([
            {"id": "s1", "kind": "stage", "title": "S"},
            {"id": "n1", "kind": "note", "stage": "s1", "markdown": "Hello."}
        ]),
    );
    let (put, held) = (entries(&tree.scratch), history(&store));
    assert_eq!(put.len(), 2);
    assert_eq!(written_again_by_the_person(&store), (0, None));
    assert_eq!(read(&store).versions().count(), 3);
    assert_eq!(entries(&tree.scratch), put);
    assert_eq!(history(&store).left_out, []);
    let keys = |history: yardlog_store::History| {
        let blocks = history
            .versions
            .into_iter()
            .filter(|version| matches!(version.of, yardlog_store::outbox::Source::Block(_)));
        blocks.map(|version| version.key).collect::<Vec<_>>()
    };
    assert_eq!(keys(history(&store)), keys(held));
}
