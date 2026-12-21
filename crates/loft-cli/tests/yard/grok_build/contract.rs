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
//! No test runs the Agents Window: that a live one delivers its hooks, shows its agent the context
//! and keeps a refused call from running is unverified.

use std::path::PathBuf;
use std::process::Command;

use software_plant::real_git;

use crate::common::repo::Repo;
use crate::common::{isolate, stderr, stdout, workspace};

/// The version whose hook and shell the contract was last read against.
const VERSION: &str = "2.0.25";

#[test]
#[ignore = "requires Grok Build's Terminal UI 2.0.25, named by LOFT_GROK_CONTRACT_BINARY or on the path as grok, and Python 3; uses a loopback model fixture"]
fn real_terminal_ui_sessions_start_through_the_hook_read_only_where_loft_is_used_and_obey_a_refusal()
 {
    let binary = std::env::var_os("LOFT_GROK_CONTRACT_BINARY").map(PathBuf::from);
    let repo = Repo::new();
    repo.git_ok(&["checkout", "--quiet", "-b", "feat/grok-contract"]);
    let mut command = Command::new("python3");
    isolate(&mut command, &repo.0.home());
    real_git::isolate(&mut command);
    let output = command
        .arg(workspace().join("crates/loft-cli/tests/yard/grok_build/contract.py"))
        .arg(env!("CARGO_BIN_EXE_loft"))
        .arg(&repo.0.0)
        .arg(repo.0.home())
        .arg(binary.unwrap_or_else(|| "grok".into()))
        .arg(VERSION)
        .output()
        .unwrap();
    let said = format!("{}{}", stdout(&output), stderr(&output));
    assert!(output.status.success(), "{said}");
}
