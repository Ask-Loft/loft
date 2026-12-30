//! Connected mode turned on by the person's sign-in: `loft.yardServer` true in git's
//! configuration, a manifest that names a remote, and a kept sign-in to that remote that covers
//! the Yard Server beside it. The remote and the Yard Server are the Software Plant's.

pub mod commands;
mod flush;
mod git_contract;
mod gives_way;
mod notice;
mod off;
mod on;
mod refused;
mod renewal;
mod several;
mod status;
mod unsigned;

use std::collections::BTreeSet;
use std::fs;

use serde_json::{Value, json};
use software_plant::remote::{Companion, Remote, RemoteScenario};
use software_plant::yard_server::Behavior;

use crate::common::Scratch;
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{granted_over, keep, kept_sign_in, name_remote};
use crate::common::yard::Yard;
use crate::yard::connected::mode::{connected, entries, write};

/// The name in git's configuration that turns connected mode on through the sign-in.
pub const SETTING: &str = "loft.yardServer";

/// What signs in again to a remote that some document of this machine is connected to.
pub const LOGIN: &str = "`loft remote login`, run in the repository connected to that remote, or \
                         `loft interface login <handle>` for another document's remote, signs in";

/// The manifest's path from the top of a tree.
pub const MANIFEST: &str = "spec/loftspec.yaml";

/// A remote with a Yard Server behind its companion resource of the kind `yard`. The Yard Server
/// answers every request 503, so that a write that asked it anything would not pass unseen.
pub fn remote() -> Remote {
    before(Behavior::Failing(503))
}

/// A companion resource of the kind `yard` with a Yard Server that behaves as `behavior` behind it.
pub fn companion(behavior: Behavior) -> Companion {
    Companion::new("yard", &["yard"]).before_yard_server(behavior)
}

/// A remote with the companion resource [`companion`] gives.
pub fn before(behavior: Behavior) -> Remote {
    Remote::start(RemoteScenario::accepting(KEY).accompanied_by(companion(behavior)))
}

/// Keeps a sign-in to each of `remotes` over its Yard Server on the machine of `yard`, and no
/// other, whose access tokens expire `seconds` from now. The tree names none of them.
pub fn covered(yard: &Yard, remotes: &[&Remote], seconds: u64) {
    let sign_ins: serde_json::Map<String, Value> = remotes
        .iter()
        .map(|remote| (remote.address(), granted_over(remote, &["yard"], seconds)))
        .collect();
    keep(&yard.scratch, &Value::from(sign_ins));
}

/// The sign-in to `remote` as the machine of `yard` keeps it now.
pub fn kept(yard: &Yard, remote: &Remote) -> Value {
    kept_sign_in(&yard.scratch.setting("remotes.json"), &remote.address()).clone()
}

/// The access token the sign-in to `remote` keeps for its Yard Server.
pub fn kept_token(yard: &Yard, remote: &Remote) -> String {
    let token = &kept(yard, remote)["resources"][0]["accessToken"];
    token.as_str().unwrap().to_owned()
}

/// Keeps the sign-in to `remote`, and no other, with a refresh token that the remote refuses.
pub fn lapse(yard: &Yard, remote: &Remote) {
    let mut lapsed = kept(yard, remote);
    lapsed["refreshToken"] = json!("one-the-remote-revoked");
    keep(&yard.scratch, &json!({ remote.address(): lapsed }));
}

/// Puts `count` entries for the Yard Server of `remote` into the outbox of `yard`'s machine.
pub fn waiting(yard: &Yard, remote: &Remote, count: usize) {
    let stage = uuid::Uuid::new_v4();
    write(
        yard,
        &json!([{"id": format!("s{stage}"), "kind": "stage", "title": "S"}]).to_string(),
        &[],
    );
    let notes: Vec<Value> = (0..count)
        .map(|n| {
            json!({"id": format!("n{n}-{stage}"), "kind": "note", "stage": format!("s{stage}"),
                "markdown": "x"})
        })
        .collect();
    let named = connected(&remote.companion("yard"));
    let before = entries(yard).len();
    write(yard, &Value::from(notes).to_string(), &named);
    assert_eq!(entries(yard).len(), before + count);
}

/// The bearer token of each batch `remote` received for its Yard Server, in the order received.
pub fn bearers(remote: &Remote) -> Vec<String> {
    let requests = remote.requests().into_iter();
    requests
        .filter(|request| request.path == "/yard/batches")
        .map(|request| request.bearer().unwrap().to_owned())
        .collect()
}

/// How many batches `remote` received for its Yard Server.
pub fn batches(remote: &Remote) -> usize {
    bearers(remote).len()
}

/// How many requests for a token `remote` received.
pub fn token_requests(remote: &Remote) -> usize {
    let requests = remote.requests().into_iter();
    requests
        .filter(|request| request.path == "/auth/token")
        .count()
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
    keep(&yard.scratch, &json!({ remote.address(): kept }));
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
