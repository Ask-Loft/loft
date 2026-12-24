//! A real Codex session with an isolated home and a loopback model fixture; no API account.

use std::process::Command;

use loft_ports::lock;
use software_plant::real_git;

use crate::common::repo::Repo;
use crate::common::served::free_port;
use crate::common::{isolate, stderr, stdout, workspace};

#[test]
#[ignore = "requires Codex 0.164.0 and Python 3; uses a loopback model fixture"]
fn real_codex_hooks_record_native_tool_activity_without_a_remote_model() {
    run("0.164.0");
}

#[test]
#[ignore = "requires Codex 0.177.4 and Python 3; uses a loopback model fixture"]
fn current_codex_plugin_counts_each_request_without_a_daemon() {
    run("0.177.4");
}

fn run(version: &str) {
    let repo = Repo::new();
    repo.git_ok(&["checkout", "--quiet", "-b", "feat/codex-contract"]);
    let mut command = Command::new("python3");
    isolate(&mut command, &repo.0.home());
    real_git::isolate(&mut command);
    let output = command
        .arg(workspace().join("crates/loft-cli/tests/yard/codex/contract.py"))
        .arg(env!("CARGO_BIN_EXE_loft"))
        .arg(&repo.0.0)
        .arg(repo.0.home())
        .arg(version)
        .arg(free_port().to_string())
        .output()
        .unwrap();
    let server = repo.0.home().join(".yard/server.lock");
    let survived = server.exists() && lock::is_held(&server).unwrap();
    let stopped = repo.0.loft_under_real_git(&["yard", "stop"]);
    assert!(
        output.status.success(),
        "{}{}",
        stdout(&output),
        stderr(&output)
    );
    assert!(stopped.status.success(), "{}", stderr(&stopped));
    assert!(
        survived,
        "The shared page server did not survive Codex exit"
    );
}
