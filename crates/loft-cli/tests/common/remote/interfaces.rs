//! Another document's Interface as the tests of `loft interface` use it: the Shelf Store's
//! lookup, added to a tree, and `loft interface` run and read.

use std::fs;
use std::process::Output;

use serde_json::Value;
use software_plant::BrowserScenario;
use software_plant::remote::Remote;

use crate::common::remote::others::{listing, shelves, shelves_remote};
use crate::common::remote::{History, signed_in};
use crate::common::{Scratch, schema};

/// The Shelf store's key.
pub const SHELF_STORE: &str = "00000000-0000-4000-8000-00000000003c";

pub const LOOKUP: &str = "00000000-0000-4000-8000-0000000000b0";

/// Writes the Interface "Shelf lookup" and has the Shelf store provide it.
pub fn add_lookup(scratch: &Scratch) {
    let path = scratch.file(FILE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!(
            "key: {LOOKUP}\nslug: shelf-lookup\nname: \"Shelf lookup\"\nbody: \"What a reader \
             of a shelf may rely on.\"\nrequirements:\n  - key: {PROMISE}\n    statement:\n      \
             form: event_driven\n      when: \"a reader asks for a book by its title\"\n      \
             system: \"the shelf store\"\n      shall: \"return the book.\"\n    criteria:\n      \
             - key: {ANSWER}\n        name: \"The returned book has the title asked for.\"\n"
        ),
    )
    .unwrap();
    scratch.edit(STORE, SCOPE, &format!("{SCOPE}provides:\n  - {LOOKUP}\n"));
}

/// A tree connected to its own remote, listing the other document where `listed`, with a
/// sign-in to the other document's remote, which holds two states of it.
pub fn ready(listed: bool) -> (Scratch, History, Remote) {
    let history = shelves();
    let remote = shelves_remote(&history);
    let scratch = Scratch::with_reading_list();
    listing(&scratch, &remote, listed);
    (scratch, history, remote)
}

/// Runs `loft interface` with `args` and no browser.
pub fn interface(scratch: &Scratch, args: &[&str]) -> Output {
    let args: Vec<&str> = ["interface"].iter().chain(args).copied().collect();
    signed_in::run(scratch, &args, BrowserScenario::Absent, None).0
}

/// The JSON document a run printed, held to the command's schema.
pub fn conforming(output: &Output) -> Value {
    schema::conforming(&output.stdout, crate::schema_json!("interface"))
}

pub const FILE: &str = "interfaces/shelf-lookup.yaml";

pub const PROMISE: &str = "00000000-0000-4000-8000-0000000000b1";

pub const ANSWER: &str = "00000000-0000-4000-8000-0000000000b2";

pub const STORE: &str = "components/shelf-store.yaml";

pub const SCOPE: &str = "scopedTo:\n  - 00000000-0000-4000-8000-00000000000a\n";
