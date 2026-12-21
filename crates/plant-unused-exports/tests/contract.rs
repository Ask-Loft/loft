//! The rust-analyzer simulator's contract suite: each scenario makes the call the indexing port
//! makes, `rust-analyzer scip` with a configuration and an index to write, of the simulator and,
//! on demand, of real rust-analyzer, and requires the same answer of both. The real half needs
//! the `rust-analyzer` component and indexes a workspace, so it is ignored by default; run it
//! with `cargo nextest run -p plant-unused-exports --run-ignored only -E 'test(/^contract::/)'`.
//! It also holds the check's reading of real indexes: the findings over a small workspace that
//! rust-analyzer itself indexes for each platform.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use plant_unused_exports::{findings, indexes_of};
use protobuf::Message;
use scip::types::Index;
use software_plant::AnalyzerScenario;

use crate::index::Written;
use crate::scratch::Scratch;

const LINUX: &str = "x86_64-unknown-linux-gnu";

/// The source files of the workspace that [`workspace`] writes.
const SOURCES: [&str; 3] = [
    "crates/shapes/src/lib.rs",
    "crates/shapes/src/lone.rs",
    "crates/uses/src/lib.rs",
];

/// Writes `text` at `path` below `root`.
fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A workspace of two crates, in `root`: `shapes`, whose exports the check holds, and `uses`,
/// exempt from it, which uses some of them, three methods only in code compiled for one
/// platform. A method call is resolved only in active code, where a path is resolved in inactive
/// code too.
fn workspace(root: &Path) {
    write(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/shapes\", \"crates/uses\"]\nresolver = \"2\"\n",
    );
    write(
        root,
        "crates/shapes/Cargo.toml",
        "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write(
        root,
        "crates/uses/Cargo.toml",
        "[package]\nname = \"uses\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nshapes = { path = \"../shapes\" }\n",
    );
    write(
        root,
        SOURCES[0],
        "pub fn used() -> Shape {\n    Shape { width: 1 }\n}\n\npub fn unused() {}\n\n\
         pub struct Shape {\n    pub width: u8,\n}\n\npub enum Turn {\n    Left,\n}\n\n\
         pub trait Sized2 {\n    fn area(&self) -> u8;\n}\n\n\
         impl Sized2 for Shape {\n    fn area(&self) -> u8 {\n        self.width\n    }\n}\n\n\
         impl Shape {\n    pub fn tested(&self) {}\n}\n\n\
         #[cfg(test)]\nmod tests {\n    #[test]\n    fn tested() {\n        super::used().tested();\n    }\n}\n\n\
         mod lone;\n\npub use lone::{Lonely, quiet};\n\n\
         impl Shape {\n    pub fn on_linux(&self) {}\n\n    pub fn on_windows(&self) {}\n\n    \
         pub fn on_macos(&self) {}\n}\n",
    );
    // Items that only their own definitions, implementation block and re-export name.
    write(
        root,
        SOURCES[1],
        "pub struct Lonely;\n\nimpl Lonely {\n    pub fn make() -> Self {\n        Lonely\n    }\n}\n\n\
         pub fn quiet(n: u8) -> u8 {\n    if n == 0 { 0 } else { quiet(n - 1) }\n}\n",
    );
    write(
        root,
        SOURCES[2],
        "use shapes::Sized2;\n\npub fn area() -> u8 {\n    let _ = shapes::Turn::Left;\n    shapes::used().area()\n}\n\n\
         #[cfg(target_os = \"linux\")]\npub fn linux() {\n    shapes::used().on_linux();\n}\n\n\
         #[cfg(windows)]\npub fn windows() {\n    shapes::used().on_windows();\n}\n\n\
         #[cfg(target_os = \"macos\")]\npub fn macos() {\n    shapes::used().on_macos();\n}\n",
    );
}

/// What a call answers, as the indexing port reads it.
#[derive(Debug)]
struct Answer {
    code: Option<i32>,
    stderr: String,
    /// The bytes of the index at the path `--output` names, where one was written.
    index: Option<Vec<u8>>,
}

impl Answer {
    /// The paths of the index's documents, where it was written and reads.
    fn documents(&self) -> Option<BTreeSet<String>> {
        let index = Index::parse_from_bytes(self.index.as_ref()?).ok()?;
        Some(
            index
                .documents
                .into_iter()
                .map(|document| document.relative_path)
                .collect(),
        )
    }
}

/// Calls `rust_analyzer` as the indexing port does over the directory `over`, for Linux, with the
/// configuration and the index in `dir`.
fn scip(mut rust_analyzer: Command, over: &Path, dir: &Path) -> Answer {
    let config = dir.join(format!("{LINUX}.json"));
    fs::write(&config, format!(r#"{{"cargo":{{"target":"{LINUX}"}}}}"#)).unwrap();
    let output = dir.join(format!("{LINUX}.scip"));
    let ran = rust_analyzer
        .arg("scip")
        .arg(over)
        .arg("--config-path")
        .arg(&config)
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    Answer {
        code: ran.status.code(),
        stderr: String::from_utf8_lossy(&ran.stderr).into_owned(),
        index: fs::read(&output).ok(),
    }
}

/// The scenario over a workspace: `rust_analyzer` exits 0 and writes an index that holds a
/// document for each source file of the workspace, by its path from the workspace's top.
fn indexes_a_workspace(rust_analyzer: Command, scratch: &Scratch) {
    let root = scratch.join("workspace");
    workspace(&root);
    let answer = scip(rust_analyzer, &root, scratch);
    let sources = SOURCES.map(str::to_owned).into();
    assert_eq!(
        (answer.code, answer.documents()),
        (Some(0), Some(sources)),
        "{}",
        answer.stderr
    );
}

/// The scenario over a directory that holds no workspace: `rust_analyzer` exits 1, writes an error
/// on standard error and writes no index.
fn fails_without_a_workspace(rust_analyzer: Command, scratch: &Scratch) {
    let empty = scratch.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let answer = scip(rust_analyzer, &empty, scratch);
    assert_eq!(answer.code, Some(1), "{answer:?}");
    assert!(answer.stderr.contains("Error: "), "{answer:?}");
    assert_eq!(answer.index, None);
}

/// The simulator installed with `scenario` in `scratch`, as `rust-analyzer` on its search path.
fn simulator(scenario: &AnalyzerScenario, scratch: &Scratch) -> Command {
    let installed = scenario.install(&scratch.join("analyzer"));
    let mut command = Command::new("rust-analyzer");
    installed.apply(&mut command);
    command
}

#[test]
fn the_simulator_indexes_a_workspace_as_rust_analyzer_does() {
    let scratch = Scratch::new("contract-index-simulated");
    let index = SOURCES
        .iter()
        .fold(Written::default(), |written, path| {
            written.refer(path, "rust-analyzer cargo shapes 0.1.0 used().")
        })
        .bytes();
    let scenario = AnalyzerScenario::default().indexing(LINUX, &index);
    indexes_a_workspace(simulator(&scenario, &scratch), &scratch);
}

#[test]
#[ignore = "needs rust-analyzer; run the contract's real half on demand"]
fn rust_analyzer_indexes_a_workspace_with_a_document_for_each_source_file() {
    let scratch = Scratch::new("contract-index-real");
    indexes_a_workspace(Command::new("rust-analyzer"), &scratch);
}

#[test]
fn the_simulator_fails_without_a_workspace_as_rust_analyzer_does() {
    let scratch = Scratch::new("contract-fails-simulated");
    let scenario = AnalyzerScenario::default().failing(LINUX, 1, "Error: no projects\n");
    fails_without_a_workspace(simulator(&scenario, &scratch), &scratch);
}

#[test]
#[ignore = "needs rust-analyzer; run the contract's real half on demand"]
fn rust_analyzer_fails_over_a_directory_that_holds_no_workspace() {
    let scratch = Scratch::new("contract-fails-real");
    fails_without_a_workspace(Command::new("rust-analyzer"), &scratch);
}

#[test]
#[ignore = "needs rust-analyzer; run the contract's real half on demand"]
fn rust_analyzer_s_indexes_of_a_workspace_give_the_exports_no_code_uses() {
    let scratch = Scratch::new("contract-findings-real");
    let root = scratch.join("workspace");
    workspace(&root);
    let indexes = indexes_of(&root, &root.join("target/unused-exports")).unwrap();
    let source = |path: &str| fs::read_to_string(root.join(path)).ok();
    let found: Vec<(String, u32, String)> = findings(&indexes, &["uses"], source)
        .into_iter()
        .map(|finding| (finding.path, finding.line, finding.name))
        .collect();
    let at = |path: &str, line: u32, name: &str| {
        (format!("crates/shapes/src/{path}"), line, name.to_owned())
    };
    assert_eq!(
        found,
        [
            at("lib.rs", 5, "unused"),
            at("lone.rs", 1, "Lonely"),
            at("lone.rs", 4, "make"),
            at("lone.rs", 9, "quiet"),
        ]
    );
}
