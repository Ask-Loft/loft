//! Connected mode turned on by the person's sign-in: `loft.yardServer` true in git's
//! configuration, a manifest that names a remote, and a kept sign-in to that remote that covers
//! the Yard Server beside it. The remote and the Yard Server are the Software Plant's.

mod commands;
mod git_contract;
mod off;
mod on;

use std::collections::BTreeSet;
use std::fs;

use software_plant::remote::{Companion, Remote, RemoteScenario};
use software_plant::yard_server::Behavior;

use crate::common::Scratch;
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{granted_over, keep, name_remote};
use crate::common::yard::Yard;
use crate::yard::connected::mode::entries;

/// The name in git's configuration that turns connected mode on through the sign-in.
pub const SETTING: &str = "loft.yardServer";

/// The manifest's path from the top of a tree.
pub const MANIFEST: &str = "spec/loftspec.yaml";

/// A remote with a Yard Server behind its companion resource of the kind `yard`. The Yard Server
/// answers every request 503, so that a write that asked it anything would not pass unseen.
pub fn remote() -> Remote {
    let yard = Companion::new("yard", &["yard"]).before_yard_server(Behavior::Failing(503));
    Remote::start(RemoteScenario::accepting(KEY).accompanied_by(yard))
}

/// The text of a manifest that names the remote at `address`, or none.
pub fn manifest(address: Option<&str>) -> String {
    let scratch = Scratch::with_reading_list();
    name_remote(&scratch, address, address.is_some());
    fs::read_to_string(scratch.0.join(MANIFEST)).unwrap()
}

/// Makes the tree of `yard` name `remote`, and keeps a sign-in to it over `kinds`, whose access
/// tokens have all expired.
pub fn sign_in(yard: &Yard, remote: &Remote, kinds: &[&str]) {
    fs::create_dir_all(yard.scratch.0.join("spec")).unwrap();
    let named = manifest(Some(&remote.address()));
    fs::write(yard.scratch.0.join(MANIFEST), named).unwrap();
    let kept = granted_over(remote, kinds, 0);
    keep(
        &yard.scratch,
        &serde_json::json!({ remote.address(): kept }),
    );
}

/// `yard` with [`SETTING`] set to `value`.
pub fn set(mut yard: Yard, value: &str) -> Yard {
    yard.git = yard.git.with_config(SETTING, value);
    yard
}

/// An open Yard Log in a tree signed in to `remote` over its Yard Server, with [`SETTING`] unset.
pub fn signed_in(remote: &Remote) -> Yard {
    let yard = Yard::new();
    yard.write("s1", "[]", &[]);
    sign_in(&yard, remote, &["yard"]);
    yard
}

/// The address of each entry waiting in the outbox of `yard`'s machine, each once.
pub fn addresses(yard: &Yard) -> Vec<String> {
    let addresses: BTreeSet<String> = entries(yard)
        .iter()
        .map(|entry| entry["to"]["endpoint"].as_str().unwrap().to_owned())
        .collect();
    addresses.into_iter().collect()
}
