//! Grok Build's real Terminal UI, run on demand against the `loft` under test, with a home of its
//! own, a model on the loopback interface and no other network. It holds the hook objects the
//! other tests invent to those the client sends, the guide's commands to the shell it gives its
//! agent, and a guard's refusal to a client that keeps the call from running. macOS alone has the sandbox it runs in. Run it with
//!
//! ```sh
//! LOFT_GROK_CONTRACT_BINARY=/path/to/grok cargo nextest run -p loft-cli --run-ignored only \
//!   -E 'test(/yard::grok_build::contract::/)'
//! ```
//!
//! [`window`] holds the Agents Window's plugin to the loader of the installed application, and
//! [`executor`] the person's hooks to what runs them there, neither of which starts it.

mod executor;
mod window;

use std::path::PathBuf;
use std::process::Command;

use software_plant::real_git;

use crate::common::repo::Repo;
use crate::common::{isolate, stderr, stdout, workspace};

/// The installed Agents Window, whose files the contracts read.
fn application() -> PathBuf {
    let named = std::env::var_os("LOFT_GROK_CONTRACT_APP").map(PathBuf::from);
    named.unwrap_or_else(|| "/Applications/Grok Build.app".into())
}

#[test]
#[ignore = "requires Grok Build's Terminal UI 2.0.25, named by LOFT_GROK_CONTRACT_BINARY or on the path as grok, and Python 3.11; uses a loopback model fixture"]
fn real_terminal_ui_sessions_run_the_installed_plugin_s_hooks_once_read_only_where_loft_is_used_and_obey_a_refusal()
 {
    let binary = std::env::var_os("LOFT_GROK_CONTRACT_BINARY").map(PathBuf::from);
    let repo = Repo::new();
    repo.git_ok(&["checkout", "--quiet", "-b", "feat/grok-contract"]);
    let mut command = Command::new("python3");
    isolate(&mut command, &repo.0.home());
    real_git::isolate(&mut command);
    let output = command
        .arg(workspace().join("crates/loft-cli/tests/yard/grok_build/contract/terminal.py"))
        .arg(env!("CARGO_BIN_EXE_loft"))
        .arg(&repo.0.0)
        .arg(repo.0.home())
        .arg(binary.unwrap_or_else(|| "grok".into()))
        .arg(super::TERMINAL_VERSION)
        .output()
        .unwrap();
    let said = format!("{}{}", stdout(&output), stderr(&output));
    assert!(output.status.success(), "{said}");
}
