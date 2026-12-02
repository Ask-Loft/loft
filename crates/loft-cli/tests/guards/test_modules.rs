//! Every test file is a module of its crate's one test binary. Each crate declares its
//! integration tests as one binary, `tests/main.rs`, so Cargo no longer finds a file of `tests/`
//! by itself: a file that no module file declares would never be compiled or run. A guard fails
//! on such a file, at any depth of `tests/`.

use std::collections::BTreeMap;
use std::fs;

use crate::common::{shown, sources, workspace};

/// Whether `text`, a module file, declares the module `name`.
fn declares(text: &str, name: &str) -> bool {
    let declaration = format!("mod {name};");
    text.lines().any(|line| {
        let line = line.trim();
        let line = match line.strip_prefix("pub") {
            Some(rest) if rest.starts_with('(') => {
                rest.split_once(") ").map_or(line, |(_, rest)| rest)
            }
            Some(rest) => rest.trim_start(),
            None => line,
        };
        line == declaration
    })
}

/// Whether the module file of the directory above `file` declares it: `main.rs` for a file
/// directly in `tests/`, else the directory's `mod.rs`.
fn declared(files: &BTreeMap<String, String>, file: &str) -> bool {
    let (dir, stem) = file.rsplit_once('/').unwrap_or(("", file));
    let stem = stem.strip_suffix(".rs").unwrap_or(stem);
    let (dir, name) = if stem == "mod" {
        dir.rsplit_once('/').unwrap_or(("", dir))
    } else {
        (dir, stem)
    };
    let parent = if dir.is_empty() {
        "main.rs".to_owned()
    } else {
        format!("{dir}/mod.rs")
    };
    files.get(&parent).is_some_and(|text| declares(text, name))
}

/// The files of one `tests/`, by their path from it, that no module file declares.
fn undeclared(files: &BTreeMap<String, String>) -> Vec<String> {
    files
        .keys()
        .filter(|file| file.as_str() != "main.rs" && !declared(files, file))
        .cloned()
        .collect()
}

#[test]
fn every_test_file_is_declared_in_its_crate_s_test_binary() {
    let mut missing = Vec::new();
    let mut crates = 0;
    for entry in fs::read_dir(workspace().join("crates")).unwrap() {
        let tests = entry.unwrap().path().join("tests");
        if !tests.is_dir() {
            continue;
        }
        crates += 1;
        let files: BTreeMap<String, String> = sources(&tests)
            .into_iter()
            .map(|path| {
                let file = path.strip_prefix(&tests).unwrap().display().to_string();
                (file.replace('\\', "/"), fs::read_to_string(&path).unwrap())
            })
            .collect();
        let shown = shown(&tests);
        missing.extend(
            undeclared(&files)
                .into_iter()
                .map(|file| format!("{shown}/{file}")),
        );
    }
    assert_eq!(crates, 8, "the scan found {crates} crates with tests");
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "declare each test file as `mod <file>;` in its directory's `mod.rs`, or in `main.rs` at \
         the top of `tests/`"
    );
}

#[test]
fn a_test_file_no_module_file_declares_is_reported_at_any_depth() {
    let tree: BTreeMap<String, String> = [
        ("main.rs", "mod check;\n#[cfg(unix)]\nmod yard;\n"),
        ("check.rs", ""),
        ("fmt.rs", ""),
        ("yard/mod.rs", "//! Yard.\n\npub mod codex;\nmod page;\n"),
        ("yard/codex/mod.rs", "pub(super) mod guards;\n"),
        ("yard/codex/guards.rs", ""),
        ("yard/codex/usage.rs", ""),
        ("yard/page.rs", ""),
        ("yard/serve.rs", ""),
    ]
    .into_iter()
    .map(|(file, text)| (file.to_owned(), text.to_owned()))
    .collect();
    assert_eq!(
        undeclared(&tree),
        ["fmt.rs", "yard/codex/usage.rs", "yard/serve.rs"]
    );
}
