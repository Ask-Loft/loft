//! A block's version too large for a batch of its own: the write that adds it is kept and puts no
//! entry for it, and the warning names it by its block's id.

use serde_json::{Value, json};
use yardlog::codec::connected::batch::{MOST_BYTES, batch, record};
use yardlog::input::read_batch;
use yardlog::record::body::Recorded;
use yardlog::record::datum::Datum;
use yardlog::write::{Context, Written};
use yardlog::{Handle, YardLog};
use yardlog_store::{Updated, YardStore};

use crate::common::{Failed, Tree, agent, at, read, write};
use crate::outbox::{connected_store, records};

/// The bytes a batch carries: a version whose text alone has as many fits none.
const MOST: usize = 1024 * 1024;

/// A store of `feat/x`'s Yard Log, in connected mode, opened with the stage `s`.
fn opened(tree: &Tree) -> YardStore {
    let store = connected_store(tree);
    write(
        &store,
        &json!([{ "id": "s", "kind": "stage", "title": "S" }]),
    );
    store
}

/// A note `id` whose text is `length` bytes long.
fn note(id: &str, length: usize) -> Value {
    json!({ "id": id, "kind": "note", "stage": "s", "markdown": "x".repeat(length) })
}

/// A write that adds a `loft` block `report` whose report is `length` bytes long, and a small note
/// `small`.
fn report_and_note(store: &YardStore, length: usize) -> Updated<Written> {
    let block = json!({ "id": "report", "kind": "loft", "stage": "s", "view": "findings" });
    let inputs = read_batch(&json!([block, note("small", 1)])).unwrap();
    let stamp = Recorded {
        commit: None,
        branch: Some("feat/x".to_owned()),
        dirty: false,
        state_root: None,
        loft: "3.0.0".to_owned(),
        at: at(0),
    };
    let report = (stamp, Datum::Text("x".repeat(length)));
    let reports = [(Handle::parse("report").unwrap(), Ok(report))].into();
    let updated = store.update(|current| {
        let mut log = current.unwrap();
        let context = Context {
            at: at(2),
            agent: agent(),
            base: None,
            send: false,
        };
        yardlog::write::write(&mut log, &inputs, &context, &reports)
            .map(|written| (log, written))
            .map_err(Failed::Refused)
    });
    updated.unwrap_or_else(|failed| panic!("{failed:?}"))
}

/// The ids of the blocks whose versions the outbox holds, oldest version first.
fn put(tree: &Tree) -> Vec<Value> {
    let versions = records(&tree.scratch, "version").into_iter();
    versions.map(|record| record["id"].clone()).collect()
}

/// The bytes of a batch that holds the last version of the block `id` of `log` alone.
fn batch_of(log: &YardLog, id: &str) -> usize {
    let key = log.find(&Handle::parse(id).unwrap()).unwrap().key;
    let (file, block) = log.block(key).unwrap();
    let version = block.versions.last().unwrap();
    batch(&[record(log.root.key, file.stage.key.stage(), block, version)]).len()
}

#[test]
fn a_loft_block_too_large_for_a_batch_of_its_own_puts_no_entry_and_the_write_puts_its_others() {
    let tree = Tree::new();
    let store = opened(&tree);
    let updated = report_and_note(&store, MOST);
    assert_eq!(put(&tree), ["s", "small"]);
    assert_eq!(updated.outboxed, 1);
    let log = read(&store);
    for id in ["report", "small"] {
        assert!(log.find(&Handle::parse(id).unwrap()).is_some(), "{id}");
    }
}

#[test]
fn the_warning_names_the_outbox_and_the_id_of_the_block_left_out_for_its_size() {
    let tree = Tree::new();
    let warning = report_and_note(&opened(&tree), MOST).unsent.unwrap();
    assert!(warning.contains(".yard/outbox"), "{warning}");
    assert!(
        warning.contains("version of report (larger than a batch carries)"),
        "{warning}"
    );
    assert!(!warning.contains("small"), "{warning}");
}

#[test]
fn a_block_s_version_whose_batch_of_one_is_exactly_one_mib_is_put_and_one_byte_more_is_not() {
    let tree = Tree::new();
    let store = opened(&tree);
    write(&store, &json!([note("n1", 1)]));
    assert_eq!(MOST_BYTES, 1024 * 1024);
    let length = MOST + 1 - batch_of(&read(&store), "n1");
    write(&store, &json!([note("n2", length)]));
    assert_eq!(batch_of(&read(&store), "n2"), MOST);
    assert_eq!(put(&tree), ["s", "n1", "n2"]);
    let over = write(&store, &json!([note("n3", length + 1)]));
    assert_eq!(batch_of(&read(&store), "n3"), MOST + 1);
    assert_eq!(put(&tree), ["s", "n1", "n2"]);
    assert!(over.unsent.unwrap().contains("version of n3 "));
}
