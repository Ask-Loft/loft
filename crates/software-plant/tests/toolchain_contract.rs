//! The toolchain simulator's contract suite: `cargo --version` answered by real `cargo`, the one
//! that builds these tests, and by the simulator has the same shape.

use std::fs;
use std::process::{self, Command, Output};

use software_plant::toolchain::{ToolReply, ToolchainScenario};

/// The one line of a version answer, when it has exactly one and it starts with `cargo `.
fn shape(output: &Output) -> (Option<i32>, bool) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let one_cargo_line = matches!(lines.as_slice(), [line] if line.starts_with("cargo "));
    (output.status.code(), one_cargo_line)
}

#[test]
fn real_cargo_and_the_simulator_answer_cargo_version_with_one_line_that_starts_with_cargo() {
    let dir = std::env::temp_dir().join(format!(
        "software-plant-toolchain-contract-{}",
        process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let installed = ToolchainScenario::default()
        .answering(
            "cargo",
            &["--version"],
            ToolReply::exits(0).stdout("cargo 1.99.0 (simulated)\n"),
        )
        .install(&dir);
    let real = Command::new(env!("CARGO"))
        .arg("--version")
        .output()
        .unwrap();
    let mut simulated = Command::new(installed.search_path().join("cargo"));
    installed.apply(&mut simulated);
    let simulated = simulated.arg("--version").output().unwrap();
    assert_eq!(shape(&real), (Some(0), true), "real cargo: {real:?}");
    assert_eq!(shape(&simulated), shape(&real));
}
