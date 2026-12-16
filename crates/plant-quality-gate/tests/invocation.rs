//! `cargo gate` runs the quality gate's binary from any directory of the repository.

use std::fs;

use crate::workspace::root;

#[test]
fn cargo_gate_is_an_alias_that_runs_the_quality_gate_s_binary() {
    let config = fs::read_to_string(root().join(".cargo/config.toml")).unwrap();
    let alias: Vec<&str> = config
        .lines()
        .skip_while(|line| line.trim() != "[alias]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .map(str::trim)
        .filter(|line| line.starts_with("gate"))
        .collect();
    assert_eq!(
        alias,
        ["gate = [\"run\", \"--quiet\", \"--package\", \"plant-quality-gate\", \"--\"]"]
    );
}
