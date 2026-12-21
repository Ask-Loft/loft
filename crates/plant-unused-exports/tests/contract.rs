//! The rust-analyzer simulator's contract suite: each scenario makes the indexing port's own call,
//! `rust-analyzer scip` with a configuration and an index to write, of the simulator and, on
//! demand, of real rust-analyzer, and requires the same answer of both. The real half needs
//! the `rust-analyzer` component and indexes a workspace, so a test run leaves it out unless
//! asked; CI's `rust` job and the quality gate run it with
//! `cargo nextest run --workspace --profile unused-exports-contract --run-ignored only`. It also
//! holds the check's reading of real indexes: the findings over a small workspace that
//! rust-analyzer itself indexes for each platform.

use std::collections::BTreeSet;
use std::env::{self, consts::EXE_SUFFIX};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use plant_unused_exports::{findings, indexes_of};
use protobuf::Message;
use scip::types::Index;
use software_plant::AnalyzerScenario;

use crate::check::LINUX;
use crate::index::Written;
use crate::scratch::Scratch;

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

/// Makes the indexing port's own call for Linux over the directory `over`, with its configuration
/// and its index in `dir`, once `set_up` points it at the rust-analyzer it reaches: the simulator,
/// or the real one on the search path, through a toolchain of rustup's or as it is.
fn scip(set_up: impl FnOnce(&mut Command) -> &mut Command, over: &Path, dir: &Path) -> Answer {
    let (mut command, output) = plant_unused_exports::scip(over, LINUX, dir).unwrap();
    let ran = set_up(&mut command).output().unwrap();
    Answer {
        code: ran.status.code(),
        stderr: String::from_utf8_lossy(&ran.stderr).into_owned(),
        index: fs::read(&output).ok(),
    }
}

/// The scenario over a workspace: rust-analyzer exits 0 and writes an index that holds a document
/// for each source file of the workspace, by its path from the workspace's top.
fn indexes_a_workspace(set_up: impl FnOnce(&mut Command) -> &mut Command, scratch: &Scratch) {
    let root = scratch.join("workspace");
    workspace(&root);
    let answer = scip(set_up, &root, scratch);
    let sources = SOURCES.map(str::to_owned).into();
    assert_eq!(
        (answer.code, answer.documents()),
        (Some(0), Some(sources)),
        "{}",
        answer.stderr
    );
}

/// The scenario over a directory that holds no workspace: rust-analyzer exits 1, writes an error
/// on standard error and writes no index.
fn fails_without_a_workspace(set_up: impl FnOnce(&mut Command) -> &mut Command, scratch: &Scratch) {
    let empty = scratch.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let answer = scip(set_up, &empty, scratch);
    assert_eq!(answer.code, Some(1), "{answer:?}");
    assert!(answer.stderr.contains("Error: "), "{answer:?}");
    assert_eq!(answer.index, None);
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
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, &index)
        .install(&scratch.join("analyzer"));
    indexes_a_workspace(|command| installed.apply(command), &scratch);
}

#[test]
#[ignore = "needs rust-analyzer; run the contract's real half on demand"]
fn rust_analyzer_indexes_a_workspace_with_a_document_for_each_source_file() {
    let scratch = Scratch::new("contract-index-real");
    indexes_a_workspace(|command| command, &scratch);
}

#[test]
fn the_simulator_fails_without_a_workspace_as_rust_analyzer_does() {
    let scratch = Scratch::new("contract-fails-simulated");
    let installed = AnalyzerScenario::default()
        .failing(LINUX, 1, "Error: no projects\n")
        .install(&scratch.join("analyzer"));
    fails_without_a_workspace(|command| installed.apply(command), &scratch);
}

#[test]
#[ignore = "needs rust-analyzer; run the contract's real half on demand"]
fn rust_analyzer_fails_over_a_directory_that_holds_no_workspace() {
    let scratch = Scratch::new("contract-fails-real");
    fails_without_a_workspace(|command| command, &scratch);
}

/// The scenario where rustup's proxy stands for a toolchain without the rust-analyzer component:
/// the call over a workspace exits 1, names `'rust-analyzer'` on standard error and writes no
/// index.
fn fails_without_the_component(
    set_up: impl FnOnce(&mut Command) -> &mut Command,
    scratch: &Scratch,
) {
    let root = scratch.join("workspace");
    workspace(&root);
    let answer = scip(set_up, &root, scratch);
    assert_eq!(answer.code, Some(1), "{answer:?}");
    assert!(answer.stderr.contains("'rust-analyzer'"), "{answer:?}");
    assert_eq!(answer.index, None);
}

#[test]
fn the_simulator_fails_without_the_component_as_rustup_s_proxy_does() {
    let scratch = Scratch::new("contract-component-simulated");
    let installed = AnalyzerScenario::default()
        .failing(
            LINUX,
            1,
            "error: 'rust-analyzer' is not installed for the custom toolchain 'no-rust-analyzer'.\n",
        )
        .install(&scratch.join("analyzer"));
    fails_without_the_component(|command| installed.apply(command), &scratch);
}

/// The directory of rustup's proxies: the one that holds the `rustup` that the search path finds.
fn rustup_proxies() -> PathBuf {
    let search = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&search)
        .find(|dir| dir.join(format!("rustup{EXE_SUFFIX}")).is_file())
        .expect("rustup is on the search path")
}

/// rustup takes a toolchain by its path where `RUSTUP_TOOLCHAIN` names a directory: one whose
/// `bin/` holds no rust-analyzer stands for a toolchain without the component, and leaves the
/// installed toolchains as they are. Only rustup's proxy reads `RUSTUP_TOOLCHAIN`, so the call's
/// search path holds rustup's proxies alone: a rust-analyzer installed otherwise and found first
/// would index the workspace without asking rustup.
#[test]
#[ignore = "needs rustup; run the contract's real half on demand"]
fn rustup_s_proxy_fails_for_a_toolchain_without_the_rust_analyzer_component() {
    let scratch = Scratch::new("contract-component-real");
    let toolchain = scratch.join("no-rust-analyzer");
    fs::create_dir_all(toolchain.join("bin")).unwrap();
    fails_without_the_component(
        |command| {
            command
                .env("PATH", rustup_proxies())
                .env("RUSTUP_TOOLCHAIN", &toolchain)
        },
        &scratch,
    );
}

/// Needing no rust-analyzer, both halves run on every test run. On Windows a program's lookup by
/// name falls back to the test's own search path, which the call cannot replace there.
#[cfg(unix)]
#[test]
fn without_rust_analyzer_on_the_search_path_the_call_cannot_start_as_under_the_simulator() {
    use std::io::ErrorKind;

    let scratch = Scratch::new("contract-missing");
    let start_on = |search: &Path| {
        let (mut command, _) = plant_unused_exports::scip(&scratch, LINUX, &scratch).unwrap();
        command.env("PATH", search);
        command.output().err().map(|error| error.kind())
    };
    let real = scratch.join("no-rust-analyzer");
    fs::create_dir_all(&real).unwrap();
    let simulated = AnalyzerScenario::missing().install(&scratch.join("analyzer"));
    assert_eq!(
        [start_on(&real), start_on(&simulated.search_path())],
        [Some(ErrorKind::NotFound); 2]
    );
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
