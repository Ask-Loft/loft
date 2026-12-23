//! The records connected mode sends of the versions that a merge brought into a copy of Yard Log.

use yardlog::YardLog;
use yardlog::actor::act::Actor;
use yardlog::codec::connected::batch::record;
use yardlog::log::Arrival;
use yardlog::record::keys::BlockKey;
use yardlog::write::settle;

use super::{merged, note};
use crate::common::{at, context, handle, main_agent, other_session, planned, write};

/// The record of the last version of the block `block`, as JSON text.
fn text_of(log: &YardLog, block: BlockKey) -> String {
    let (file, block) = log.block(block).unwrap();
    let version = block.versions.last().unwrap();
    record(log.root.key, file.stage.key.stage(), block, version)
}

/// The version a record holds, as the text written.
fn version_of(record: &str) -> &str {
    &record[record.find("\"version\":{").unwrap()..]
}

/// The copy that writes a note `same` in the stage both copies hold, and the copy that a merge
/// brings it into, which holds a note of that id already.
fn copies() -> (YardLog, YardLog, BlockKey) {
    let base = planned();
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    write(&mut ours, &note("same", "O"), &context(&main_agent(), 5));
    write(
        &mut theirs,
        &note("same", "In /Users/ada/shelf."),
        &context(&other_session(), 10),
    );
    let key = theirs.find(&handle("same")).unwrap().key;
    let ours = merged(Some(&base), &ours, &theirs);
    (theirs, ours, key)
}

#[test]
fn a_version_that_a_merge_brought_gives_the_same_version_pending_and_settled_as_where_it_was_written()
 {
    let (written, mut brought, key) = copies();
    let arrived = |log: &YardLog| log.block(key).unwrap().1.versions[0].arrived;
    let expected = text_of(&written, key);
    assert_eq!(arrived(&brought), Some(Arrival::Pending));
    assert_eq!(version_of(&text_of(&brought, key)), version_of(&expected));
    settle::settle(&mut brought, at(50), Actor::Agent(main_agent())).unwrap();
    assert!(matches!(arrived(&brought), Some(Arrival::At(_))));
    assert_eq!(version_of(&text_of(&brought, key)), version_of(&expected));
}

#[test]
fn a_record_s_id_is_the_id_its_block_has_as_the_record_is_written() {
    let (written, mut brought, key) = copies();
    assert!(text_of(&written, key).contains("\"id\":\"same\""));
    settle::settle(&mut brought, at(50), Actor::Agent(main_agent())).unwrap();
    assert!(text_of(&brought, key).contains("\"id\":\"same-2\""));
}
