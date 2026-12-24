//! What `loft.yardServer`, the tree's manifest and the kept sign-ins decide together: the address
//! of the Yard Server, or the one reason that keeps connected mode off, each told apart.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use software_plant::GitScenario;
use software_plant::git::{Call, YardCall};
use yardlog_store::git::YardGit;

use super::{Reason, SETTING, covered, signed_in};

const REMOTE: &str = "https://loft.example.com/documents/one";
const YARD_SERVER: &str = "https://loft.example.com/yard";

/// A tree and a `remotes.json` in a scratch directory, which is removed when it is dropped.
struct Scratch(PathBuf);

impl Scratch {
    /// A tree whose manifest names [`REMOTE`], to which a sign-in over [`YARD_SERVER`] is kept.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("loft-mode-{}", uuid::Uuid::new_v4()));
        let scratch = Self(dir);
        fs::create_dir_all(scratch.0.join("spec")).unwrap();
        scratch.manifest(&format!("format: loftspec/1\nremote: {REMOTE}\n"));
        scratch.sign_ins(&kept(&json!([{ "resource": YARD_SERVER, "kind": "yard" }])));
        scratch
    }

    fn manifest(&self, text: &str) {
        fs::write(self.0.join("spec/loftspec.yaml"), text).unwrap();
    }

    fn file(&self) -> PathBuf {
        self.0.join("remotes.json")
    }

    fn sign_ins(&self, text: &str) {
        fs::write(self.file(), text).unwrap();
    }

    /// What decides, with git answering from `git`.
    fn decided_by(&self, git: &GitScenario) -> Result<String, Reason> {
        let installed = git.install(&self.0);
        let git = YardGit::from_command(move || installed.git());
        signed_in(&git, &self.0, Some(&self.file()))
    }

    /// What decides with [`SETTING`] true.
    fn decided(&self) -> Result<String, Reason> {
        self.decided_by(&set("true"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A repository whose configuration sets [`SETTING`] to `value`.
fn set(value: &str) -> GitScenario {
    GitScenario::clean_on("main").with_config(SETTING, value)
}

/// A `remotes.json` that keeps a sign-in to [`REMOTE`] that lists the companions `resources`.
fn kept(resources: &Value) -> String {
    json!({ "remotes": { REMOTE: {
        "tokenEndpoint": "https://loft.example.com/token", "resource": REMOTE,
        "clientId": "c", "accessToken": "a", "expiresAt": "2026-01-01T00:00:00Z",
        "refreshToken": "r", "resources": resources,
    } } })
    .to_string()
}

#[test]
fn the_setting_the_manifest_s_remote_and_its_sign_in_give_the_yard_server_s_address() {
    assert_eq!(Scratch::new().decided(), Ok(YARD_SERVER.to_owned()));
}

#[test]
fn an_unset_or_false_setting_and_a_git_that_fails_leave_connected_mode_unasked() {
    let scratch = Scratch::new();
    let failing = [YardCall::Flag, YardCall::Config]
        .into_iter()
        .fold(set("true"), |git, call| {
            git.failing(Call::Yard(call), 128, "fatal: broken\n")
        });
    for git in [GitScenario::clean_on("main"), set("false"), failing] {
        assert_eq!(scratch.decided_by(&git), Err(Reason::Unasked));
    }
    let missing = YardGit::from_command(|| Command::new("/no/such/git"));
    let decided = signed_in(&missing, &scratch.0, Some(&scratch.file()));
    assert_eq!(decided, Err(Reason::Unasked));
}

#[test]
fn a_setting_that_git_reads_as_no_boolean_is_told_apart_from_a_git_that_fails() {
    let decided = Scratch::new().decided_by(&set("perhaps"));
    assert_eq!(decided, Err(Reason::NotBoolean));
}

#[test]
fn a_manifest_that_is_absent_does_not_read_or_names_no_remote_is_each_a_reason_of_its_own() {
    let scratch = Scratch::new();
    scratch.manifest("format: loftspec/1\n");
    assert_eq!(scratch.decided(), Err(Reason::NoRemote));
    for damaged in ["remote: [\n", "", "remote:\n  - one\n"] {
        scratch.manifest(damaged);
        assert_eq!(
            scratch.decided(),
            Err(Reason::UnreadManifest),
            "{damaged:?}"
        );
    }
    fs::remove_file(scratch.0.join("spec/loftspec.yaml")).unwrap();
    assert_eq!(scratch.decided(), Err(Reason::NoManifest));
}

#[test]
fn a_missing_sign_in_is_told_apart_from_sign_ins_that_do_not_read() {
    let scratch = Scratch::new();
    let none = || Err(Reason::NoSignIn(REMOTE.to_owned()));
    let elsewhere = kept(&json!([])).replace(REMOTE, "https://other.example.com/one");
    let refused = json!({ "remotes": { REMOTE: "no sign-in" } }).to_string();
    let unusable = kept(&json!([{ "resource": YARD_SERVER, "kind": "yard" }]))
        .replace(r#""refreshToken""#, r#""refreshing":true,"refreshToken""#);
    for text in [r#"{"remotes":{}}"#, &elsewhere, &refused, &unusable] {
        scratch.sign_ins(text);
        assert_eq!(scratch.decided(), none(), "{text}");
    }
    for text in ["", "{", "[]", "{}", r#"{"remotes":[]}"#] {
        scratch.sign_ins(text);
        let unread = Err(Reason::UnreadSignIns(scratch.file()));
        assert_eq!(scratch.decided(), unread, "{text:?}");
    }
    fs::remove_file(scratch.file()).unwrap();
    assert_eq!(scratch.decided(), none(), "a missing file");
}

#[test]
fn a_sign_in_that_lists_no_yard_server_on_the_remote_s_origin_covers_none() {
    let scratch = Scratch::new();
    for resources in [
        json!([]),
        json!([{ "resource": YARD_SERVER, "kind": "notes" }]),
        json!([{ "resource": "https://other.example.com/yard", "kind": "yard" }]),
    ] {
        scratch.sign_ins(&kept(&resources));
        let uncovered = Err(Reason::NoYardServer(REMOTE.to_owned()));
        assert_eq!(scratch.decided(), uncovered, "{resources}");
    }
}

#[test]
fn a_known_setting_with_no_directory_for_the_sign_ins_has_no_home() {
    let scratch = Scratch::new();
    let installed = set("true").install(&scratch.0);
    let git = YardGit::from_command(move || installed.git());
    let tree: &Path = &scratch.0;
    assert_eq!(signed_in(&git, tree, None), Err(Reason::Homeless));
}

#[test]
fn a_write_asks_git_nothing_while_no_kept_sign_in_covers_a_yard_server() {
    let scratch = Scratch::new();
    let unasked = || YardGit::from_command(|| panic!("git is asked"));
    let file = scratch.file();
    for text in ["{", r#"{"remotes":{}}"#, &kept(&json!([]))] {
        scratch.sign_ins(text);
        assert_eq!(covered(&unasked(), &scratch.0, Some(&file)), None, "{text}");
    }
    fs::remove_file(&file).unwrap();
    assert_eq!(covered(&unasked(), &scratch.0, Some(&file)), None);
    assert_eq!(covered(&unasked(), &scratch.0, None), None);
}

#[test]
fn a_write_asks_git_where_a_kept_sign_in_covers_a_yard_server() {
    let scratch = Scratch::new();
    for (value, expected) in [("true", Some(YARD_SERVER.to_owned())), ("false", None)] {
        let installed = set(value).install(&scratch.0);
        let git = YardGit::from_command(move || installed.git());
        let address = covered(&git, &scratch.0, Some(&scratch.file()));
        assert_eq!(address, expected, "{value}");
    }
}
