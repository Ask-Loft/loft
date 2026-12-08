//! The reference outputs under `testdata/v1/` are written by a v1 implementation alone, never by
//! loftspec: each `v1-lint.json` and `v1-ears.json` keeps the SHA-256 that
//! `testdata/v1/outputs.sha256` records for it, so that an edit no v1 implementation made fails
//! here rather than making a parity failure disappear.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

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

/// Each v1 output under `dir` whose sum its record does not give, and each recorded output the
/// tree lacks, named by its path.
fn findings(dir: &Path) -> Vec<String> {
    let record = recorded(&fs::read_to_string(dir.join(RECORD)).unwrap_or_default());
    let found = outputs(dir);
    let mut findings = Vec::new();
    for (path, sum) in &found {
        match record.get(path) {
            None => findings.push(format!("{path} is not listed in {RECORD}")),
            Some(listed) if listed != sum => {
                findings.push(format!(
                    "{path} has the SHA-256 {sum}, and {RECORD} records {listed}"
                ));
            }
            Some(_) => {}
        }
    }
    for path in record.keys().filter(|path| !found.contains_key(*path)) {
        findings.push(format!("{path} is listed in {RECORD} and missing"));
    }
    findings
}

/// A scratch copy of v1 outputs: `files` by their paths, and the record `record`.
struct Planted(PathBuf);

impl Planted {
    fn new(name: &str, files: &[(&str, &str)], record: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("loftspec-v1-outputs-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (path, text) in files {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(RECORD), record).unwrap();
        Self(dir)
    }
}

impl Drop for Planted {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The SHA-256 of `text`, as the record writes it.
fn sum(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

#[test]
fn each_v1_lint_and_ears_output_has_the_sha256_its_record_gives() {
    let found = outputs(&v1_dir());
    assert!(
        found.len() >= 4,
        "the scan found {} v1 outputs",
        found.len()
    );
    assert_eq!(findings(&v1_dir()), Vec::<String>::new(), "{RULE}");
}

#[test]
fn a_v1_output_whose_sha256_differs_from_its_record_is_named() {
    let planted = Planted::new(
        "differs",
        &[("export/v1-lint.json", "[]\n")],
        &format!("{}  export/v1-lint.json\n", sum("[ ]\n")),
    );
    let found = findings(&planted.0);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("export/v1-lint.json has the SHA-256"),
        "{found:?}"
    );
}

#[test]
fn a_v1_output_the_record_does_not_list_is_named() {
    let planted = Planted::new(
        "unlisted",
        &[
            ("export/v1-lint.json", "[]\n"),
            ("export/v1-ears.json", "{}\n"),
        ],
        &format!("{}  export/v1-lint.json\n", sum("[]\n")),
    );
    assert_eq!(
        findings(&planted.0),
        ["export/v1-ears.json is not listed in outputs.sha256"]
    );
}

#[test]
fn a_recorded_output_the_tree_lacks_is_named() {
    let planted = Planted::new(
        "missing",
        &[("export/v1-lint.json", "[]\n")],
        &format!(
            "{}  export/v1-lint.json\n{}  gone/v1-ears.json\n",
            sum("[]\n"),
            sum("{}\n")
        ),
    );
    assert_eq!(
        findings(&planted.0),
        ["gone/v1-ears.json is listed in outputs.sha256 and missing"]
    );
}
