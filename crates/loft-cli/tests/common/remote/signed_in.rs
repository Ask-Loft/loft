//! Running `loft remote` against the remote simulator: a manifest that names the remote, a
//! sign-in kept in `loft/remotes.json`, the browser simulator in `BROWSER`, and the repository
//! whose history holds each published state.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use loftspec::change::publish::{Lock, PublishedAt};
use loftspec::codec;
use loftspec::paths::{MANIFEST, SpecPath};
use serde_json::{Value, json};
use software_plant::remote::wire::sha256_hex;
use software_plant::remote::{Grant, Remote, StoredState};
use software_plant::{BrowserScenario, Clock, GitScenario, InstalledBrowser};

use crate::common::remote::{History, spec};
use crate::common::{EPOCH, Scratch, tree};

/// Rewrites the manifest under `scratch` to name `remote`, marked `connected` or not.
pub fn name_remote(scratch: &Scratch, remote: Option<&str>, connected: bool) {
    let mut document = codec::read(&tree(&scratch.0)).unwrap();
    document.connected = connected;
    document.remote = remote.map(str::to_owned);
    let manifest = SpecPath::new(MANIFEST);
    fs::write(scratch.file(MANIFEST), &codec::write(&document)[&manifest]).unwrap();
}

/// The path of `loft/remotes.json` for `scratch`.
pub fn sign_ins_file(scratch: &Scratch) -> PathBuf {
    scratch.config().join("remotes.json")
}

/// Every sign-in `loft/remotes.json` holds for `scratch`, by address.
pub fn sign_ins(scratch: &Scratch) -> Value {
    scratch.setting("remotes.json")["remotes"].clone()
}

/// The sign-in that `file`, a `loft/remotes.json` read as JSON, keeps for `address`: the entry
/// its `remotes` holds under the address, or `null`.
pub fn kept_sign_in<'a>(file: &'a Value, address: &str) -> &'a Value {
    &file["remotes"][address]
}

/// A sign-in to `remote` as `loft` keeps it, its access token expiring `seconds` from now by
/// the system clock, as a token does, issued by the simulator so that the remote admits it.
pub fn granted(remote: &Remote, seconds: u64) -> Value {
    let grant = remote.grant();
    kept_from(remote, &remote.resource(), &grant, seconds)
}

/// A sign-in to `remote` over its protected resource and the companion resources of `kinds`, as
/// `loft` keeps it, issued by the simulator without a browser: every access token, each companion
/// resource's among them, expires `seconds` from now by the system clock.
pub fn granted_over(remote: &Remote, kinds: &[&str], seconds: u64) -> Value {
    let own = remote.resource();
    let companions: Vec<String> = kinds.iter().map(|kind| remote.companion(kind)).collect();
    let mut resources = vec![own.as_str()];
    resources.extend(companions.iter().map(String::as_str));
    let grant = remote.grant_over(&resources);
    let mut sign_in = kept_from(remote, &own, &grant, seconds);
    let expires = sign_in["expiresAt"].clone();
    let listed = kinds.iter().zip(&companions).map(|(kind, resource)| {
        json!({ "resource": resource, "kind": kind,
            "accessToken": grant.access[resource], "expiresAt": expires })
    });
    sign_in["issuer"] = json!(remote.issuer());
    sign_in["resources"] = Value::Array(listed.collect());
    sign_in
}

/// A sign-in to `remote` for `resource` as `loft` keeps it, with the six members alone: the
/// client and tokens of `grant`, which `remote` issued, its access token expiring `seconds` from
/// now by the system clock.
pub fn kept_from(remote: &Remote, resource: &str, grant: &Grant, seconds: u64) -> Value {
    json!({
        "tokenEndpoint": format!("{}/auth/token", remote.origin()),
        "resource": resource,
        "clientId": grant.client_id,
        "accessToken": grant.access_token,
        "expiresAt": PublishedAt::from_unix_seconds(real_now() + seconds).unwrap().to_string(),
        "refreshToken": grant.refresh_token,
    })
}

/// Writes `sign_ins`, by address, as `loft/remotes.json` for `scratch`.
pub fn keep(scratch: &Scratch, sign_ins: &Value) {
    fs::create_dir_all(scratch.config()).unwrap();
    let file = json!({ "remotes": sign_ins });
    fs::write(sign_ins_file(scratch), file.to_string()).unwrap();
}

/// The `loft` command at [`EPOCH`], the browser simulator behaving as `browser`, and the git
/// simulator answering from `git` or no `git` at all.
pub fn command(
    scratch: &Scratch,
    browser: BrowserScenario,
    git: Option<&GitScenario>,
) -> (Command, InstalledBrowser) {
    command_at(scratch, browser, git, &Clock::fixed(EPOCH))
}

/// The `loft` command as [`command`] gives it, with its time from `clock`.
pub fn command_at(
    scratch: &Scratch,
    browser: BrowserScenario,
    git: Option<&GitScenario>,
    clock: &Clock,
) -> (Command, InstalledBrowser) {
    let dir = scratch.plant().join("browser");
    fs::create_dir_all(&dir).unwrap();
    let installed = browser.install(&dir);
    let mut command = scratch.command(git, clock);
    installed.apply(&mut command);
    (command, installed)
}

/// Runs `loft` with `args` as [`command`] gives it.
pub fn run(
    scratch: &Scratch,
    args: &[&str],
    browser: BrowserScenario,
    git: Option<&GitScenario>,
) -> (Output, InstalledBrowser) {
    let (mut command, installed) = command(scratch, browser, git);
    (command.args(args).output().unwrap(), installed)
}

/// An address in the form a Loft server gives a document, on the made-up `origin`, for a remote
/// that no test serves.
pub fn example_address(origin: &str) -> String {
    format!("{origin}/loft/t/acme/api/v2/documents/one/remote")
}

/// The JSON document a run printed.
pub fn document(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "no JSON on standard output\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

/// The commit that published sequence `sequence` in [`repository`].
pub fn commit(sequence: usize) -> String {
    format!("{sequence:040x}")
}

/// An object id for `text`, as the scenario names it.
fn object(text: &str) -> String {
    sha256_hex(text.as_bytes())[..40].to_owned()
}

/// The bytes of a stored state's lock, as `loft.lock.json` holds them.
pub fn lock_bytes(state: &StoredState) -> Vec<u8> {
    Lock::read(state.lock.to_string().as_bytes())
        .unwrap()
        .to_bytes()
}

/// Writes `state` as the tree under `scratch`, its lock as `loft.lock.json`.
pub fn place(scratch: &Scratch, state: &StoredState) {
    fs::remove_dir_all(scratch.0.join("spec")).unwrap();
    for (path, bytes) in spec(&state.files) {
        let target = scratch.file(path.as_str());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, bytes).unwrap();
    }
    fs::write(scratch.0.join("loft.lock.json"), lock_bytes(state)).unwrap();
}

/// A repository on `main` whose history published each state of `history`, one commit each,
/// with its tree under `scratch` at the last state; the commits that published `sequences`
/// alone are in the history.
pub fn repository(scratch: &Scratch, history: &History, sequences: &[usize]) -> GitScenario {
    place(scratch, history.states.last().unwrap());
    let commits: Vec<String> = sequences.iter().map(|sequence| commit(*sequence)).collect();
    let listed: Vec<&str> = commits.iter().map(String::as_str).collect();
    let mut scenario = GitScenario::clean_on("main").lock_history(&listed);
    for sequence in sequences {
        let state = &history.states[sequence - 1];
        let commit = commit(*sequence);
        scenario = scenario.base(&commit, &commit);
        let lock = String::from_utf8(lock_bytes(state)).unwrap();
        scenario = scenario.file_at(&commit, "loft.lock.json", &object(&lock), &lock);
        for (path, text) in &state.files {
            scenario = scenario.file_at(&commit, path, &object(text), text);
        }
    }
    scenario
}

/// The time now by the system clock, in seconds since the Unix epoch.
pub fn real_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
