//! The check over a workspace that rust-analyzer itself indexes: the rules' reading of a real
//! index, kept apart from the indexes the other tests write.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use plant_unused_exports::{findings, indexes_of};

/// A scratch workspace removed when it is dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `text` at `path` below `root`.
fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A workspace of two crates: `shapes`, whose exports the check holds, and `uses`, exempt from
/// it, which uses some of them, three methods only in code compiled for one platform. A method
/// call is resolved only in active code, where a path is resolved in inactive code too.
fn workspace() -> Scratch {
    let root = env::temp_dir().join(format!("plant-unused-exports-{}", process::id()));
    let _ = fs::remove_dir_all(&root);
    write(
        &root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/shapes\", \"crates/uses\"]\nresolver = \"2\"\n",
    );
    write(
        &root,
        "crates/shapes/Cargo.toml",
        "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write(
        &root,
        "crates/uses/Cargo.toml",
        "[package]\nname = \"uses\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nshapes = { path = \"../shapes\" }\n",
    );
    write(
        &root,
        "crates/shapes/src/lib.rs",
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
        &root,
        "crates/shapes/src/lone.rs",
        "pub struct Lonely;\n\nimpl Lonely {\n    pub fn make() -> Self {\n        Lonely\n    }\n}\n\n\
         pub fn quiet(n: u8) -> u8 {\n    if n == 0 { 0 } else { quiet(n - 1) }\n}\n",
    );
    write(
        &root,
        "crates/uses/src/lib.rs",
        "use shapes::Sized2;\n\npub fn area() -> u8 {\n    let _ = shapes::Turn::Left;\n    shapes::used().area()\n}\n\n\
         #[cfg(target_os = \"linux\")]\npub fn linux() {\n    shapes::used().on_linux();\n}\n\n\
         #[cfg(windows)]\npub fn windows() {\n    shapes::used().on_windows();\n}\n\n\
         #[cfg(target_os = \"macos\")]\npub fn macos() {\n    shapes::used().on_macos();\n}\n",
    );
    Scratch(root)
}

#[test]
fn rust_analyzer_s_indexes_of_a_workspace_give_the_exports_no_code_uses() {
    let workspace = workspace();
    let indexes = indexes_of(&workspace.0, &workspace.0.join("target/unused-exports")).unwrap();
    let source = |path: &str| fs::read_to_string(workspace.0.join(path)).ok();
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
