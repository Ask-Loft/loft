//! `cargo gate` runs the quality gate's binary from any directory of the repository.

use std::fs;
use std::path::Path;

const WORKSPACE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn cargo_gate_is_an_alias_that_runs_the_quality_gate_s_binary() {
    let config = fs::read_to_string(Path::new(WORKSPACE).join(".cargo/config.toml")).unwrap();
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
