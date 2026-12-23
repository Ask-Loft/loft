//! The setting that turns connected mode on, under real git, which alone says whose configuration
//! counts for which worktree: a repository's own for each of its worktrees and for no other
//! repository, the person's global one for every repository, and that of the tree a command writes,
//! whichever directory it runs in. The git simulator answers from one configuration for every
//! directory, so it cannot tell them apart. `loft yard status` speaks for the tree it runs in, and
//! outside a repository for the two variables alone.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;
use software_plant::remote::Remote;
use software_plant::{Clock, real_git};

use super::{MANIFEST, SETTING, addresses, manifest, remote, sign_in};
use crate::common::EPOCH;
use crate::common::yard::{BRANCH, Yard, document};
use crate::yard::connected::mode::{STAGE_BATCH, connected, pairs};

/// A repository of real git at `dir`, on `branch`, whose one commit holds a manifest that names
/// the remote at `address`.
fn repository(dir: &Path, address: &str) {
    fs::create_dir_all(dir.join("spec")).unwrap();
    fs::write(dir.join(MANIFEST), manifest(Some(address))).unwrap();
    real_git::git(dir, &["init", "-q", "-b", BRANCH]);
    real_git::git(dir, &["add", "."]);
    real_git::git(dir, &["commit", "-q", "-m", "Name the remote"]);
}

/// A machine whose person is signed in to `remote`, with room beside its scratch tree for
/// repositories of real git, and the person's global configuration, empty.
fn machine(remote: &Remote) -> Yard {
    let yard = Yard::new();
    sign_in(&yard, remote, &["yard"]);
    fs::create_dir_all(yard.scratch.plant()).unwrap();
    fs::write(global(&yard), "").unwrap();
    yard
}

/// The person's global configuration of git on the machine of `yard`.
fn global(yard: &Yard) -> PathBuf {
    yard.scratch.home().join("gitconfig")
}

/// Writes a stage in Yard Log under real git from `dir`, with `extra` arguments, on the machine
/// of `yard`; the addresses of the entries it put.
fn written_from(yard: &Yard, dir: &Path, extra: &[&str]) -> Vec<String> {
    // Without it, a session's later write would follow its working stage to an earlier tree.
    let _ = fs::remove_dir_all(yard.scratch.home().join(".yard"));
    let input = yard.scratch.home().join("batch.json");
    fs::write(&input, STAGE_BATCH).unwrap();
    let mut command = yard.scratch.command(None, &Clock::fixed(EPOCH));
    let output: Output = real_git::isolate(&mut command)
        .env("GIT_CONFIG_GLOBAL", global(yard))
        .current_dir(dir)
        .args(["yard", "write", "--session", "s1", "--format", "json"])
        .arg("--input")
        .arg(&input)
        .args(extra)
        .output()
        .unwrap();
    let written: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(written["outcome"], "written", "{written}");
    addresses(yard)
}

const NOWHERE: [&str; 0] = [];

#[test]
fn the_setting_in_a_repository_s_own_configuration_covers_each_of_its_worktrees() {
    let remote = remote();
    let yard = machine(&remote);
    let (main, linked) = (
        yard.scratch.plant().join("main"),
        yard.scratch.plant().join("linked"),
    );
    repository(&main, &remote.address());
    let at = linked.display().to_string();
    real_git::git(&main, &["worktree", "add", "-q", "-b", "feat/second", &at]);
    real_git::git(&main, &["config", "--local", SETTING, "true"]);
    let other = yard.scratch.plant().join("other");
    repository(&other, &remote.address());
    for worktree in [&main, &linked] {
        let put = written_from(&yard, worktree, &[]);
        assert_eq!(put, [remote.companion("yard")], "{}", worktree.display());
    }
    assert_eq!(written_from(&yard, &other, &[]), NOWHERE);
}

#[test]
fn the_setting_in_the_person_s_global_configuration_covers_every_repository_signed_in_to() {
    let remote = remote();
    let yard = machine(&remote);
    fs::write(global(&yard), "[loft]\n\tyardServer = true\n").unwrap();
    for name in ["one", "two"] {
        let dir = yard.scratch.plant().join(name);
        repository(&dir, &remote.address());
        assert_eq!(
            written_from(&yard, &dir, &[]),
            [remote.companion("yard")],
            "{name}"
        );
    }
    let stranger = yard.scratch.plant().join("stranger");
    repository(&stranger, "https://loft.example.com/documents/two");
    assert_eq!(written_from(&yard, &stranger, &[]), NOWHERE);
}

#[test]
fn the_tree_whose_yard_log_is_written_decides_whichever_directory_the_command_runs_in() {
    let remote = remote();
    let yard = machine(&remote);
    let (on, off) = (
        yard.scratch.plant().join("on"),
        yard.scratch.plant().join("off"),
    );
    for dir in [&on, &off] {
        repository(dir, &remote.address());
    }
    real_git::git(&on, &["config", "--local", SETTING, "true"]);
    let to = |dir: &Path| dir.display().to_string();
    let put = written_from(&yard, &off, &["--tree", &to(&on)]);
    assert_eq!(put, [remote.companion("yard")]);
    assert_eq!(written_from(&yard, &on, &["--tree", &to(&off)]), NOWHERE);
}

/// `loft yard status` under real git from `dir` on the machine of `yard`, under `variables`.
fn status_from(yard: &Yard, dir: &Path, variables: &[(&'static str, String)]) -> Value {
    let mut command = yard.scratch.command(None, &Clock::fixed(EPOCH));
    let output = real_git::isolate(&mut command)
        .env("GIT_CONFIG_GLOBAL", global(yard))
        .envs(pairs(variables))
        .current_dir(dir)
        .args(["yard", "status", "--format", "json"])
        .output()
        .unwrap();
    document("status", &output)
}

#[test]
fn outside_a_repository_the_two_variables_alone_decide_what_status_says() {
    let remote = remote();
    let yard = machine(&remote);
    let outside = yard.scratch.plant();
    // The tree the machine is signed in from holds a manifest, and is no repository.
    for value in ["true", "perhaps"] {
        fs::write(global(&yard), format!("[loft]\n\tyardServer = {value}\n")).unwrap();
        for dir in [&outside, &yard.scratch.0] {
            let off = status_from(&yard, dir, &[]);
            assert_eq!(
                (&off["connected"], &off["why"]),
                (&Value::from(false), &Value::Null)
            );
        }
    }
    let named = connected("http://127.0.0.1:1");
    let on = status_from(&yard, &outside, &named);
    assert_eq!(on["endpoint"], "http://127.0.0.1:1");
    let one = status_from(&yard, &outside, &named[1..]);
    assert_eq!(one["why"], "LOFT_YARD_SERVER_ENDPOINT is unset or empty");
}

#[test]
fn status_speaks_for_the_tree_whose_subdirectory_it_runs_in_on_a_detached_head_too() {
    let remote = remote();
    let yard = machine(&remote);
    let dir = yard.scratch.plant().join("main");
    repository(&dir, &remote.address());
    real_git::git(&dir, &["config", "--local", SETTING, "true"]);
    real_git::git(&dir, &["checkout", "-q", "--detach"]);
    let on = status_from(&yard, &dir.join("spec"), &[]);
    assert_eq!(on["endpoint"], remote.companion("yard"));
}
