//! The reference outputs under `testdata/v1/` are written by a v1 implementation alone, never by
//! loftspec: each `v1-lint.json` and `v1-ears.json` keeps the SHA-256 that
//! `testdata/v1/outputs.sha256` records for it, so that an edit no v1 implementation made fails
//! here rather than making a parity failure disappear. A rewrite from v1 records the new sums in
//! a commit of its own, which the branch check holds.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The record of the outputs' sums, in `testdata/v1/`, as `sha256sum` writes it.
const RECORD: &str = "outputs.sha256";

/// The names of the files a v1 implementation writes beside an export.
const OUTPUTS: [&str; 2] = ["v1-lint.json", "v1-ears.json"];

/// What a finding of the guard ends with.
const RULE: &str = "the v1 outputs are written only by a v1 implementation; never edit or \
                    regenerate them to make a failure disappear. When v1 rewrites them, record \
                    their sums in testdata/v1/outputs.sha256 in a commit of its own";

fn v1_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/v1")
}

/// Each v1 output under `dir`, by its path from `dir`, with its SHA-256 in hexadecimal.
fn outputs(dir: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if OUTPUTS.iter().any(|name| path.ends_with(name)) {
                let relative = path.strip_prefix(dir).unwrap().to_string_lossy();
                let sum = format!("{:x}", Sha256::digest(fs::read(&path).unwrap()));
                found.insert(relative.replace('\\', "/"), sum);
            }
        }
    }
    found
}

/// The sums a record lists, by path.
fn recorded(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once("  "))
        .map(|(sum, path)| (path.to_owned(), sum.to_owned()))
        .collect()
}

#[test]
fn each_v1_lint_and_ears_output_has_the_sha256_its_record_gives() {
    let dir = v1_dir();
    let found = outputs(&dir);
    assert!(
        found.len() >= 4,
        "the scan found {} v1 outputs",
        found.len()
    );
    let record = recorded(&fs::read_to_string(dir.join(RECORD)).unwrap());
    // Each path whose sum differs, that the record leaves out or that the tree lacks shows in
    // the difference of the two maps.
    assert_eq!(found, record, "{RULE}");
}
