//! Every test file is a module of its crate's one test binary. Each crate declares its
//! integration tests as one binary, `tests/main.rs`, so Cargo no longer finds a file of `tests/`
//! by itself: a file that no module file declares would never be compiled or run. A guard fails
//! on such a file, at any depth of `tests/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::common::{shown, sources, workspace};

/// Whether `text`, a module file, declares the module `name`.
fn declares(text: &str, name: &str) -> bool {
    let declaration = format!("mod {name};");
    text.lines().any(|line| {
        let line = line.trim();
        let line = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        line == declaration
    })
}

/// The files that `text`, the module file at `file`, mounts with `#[path = "…"]`, by their path
/// from `tests/`.
fn mounted(file: &str, text: &str) -> Vec<String> {
    let dir = file.rsplit_once('/').map_or("", |(dir, _)| dir);
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("#[path = \"")?.strip_suffix("\"]"))
        .map(|path| {
            if dir.is_empty() {
                path.to_owned()
            } else {
                format!("{dir}/{path}")
            }
        })
        .collect()
}

/// Whether the module file of the directory above `file` declares it: `main.rs` for a file
/// directly in `tests/`, else the directory's `mod.rs` or the file named as the directory.
fn declared(files: &BTreeMap<String, String>, file: &str) -> bool {
    let (dir, stem) = file.rsplit_once('/').unwrap_or(("", file));
    let stem = stem.strip_suffix(".rs").unwrap_or(stem);
    let (dir, name) = if stem == "mod" {
        dir.rsplit_once('/').unwrap_or(("", dir))
    } else {
        (dir, stem)
    };
    let parents = if dir.is_empty() {
        vec!["main.rs".to_owned()]
    } else {
        vec![format!("{dir}/mod.rs"), format!("{dir}.rs")]
    };
    parents
        .iter()
        .any(|parent| files.get(parent).is_some_and(|text| declares(text, name)))
}

/// The files of one `tests/`, by their path from it, that no module file declares or mounts.
fn undeclared(files: &BTreeMap<String, String>) -> Vec<String> {
    let mounts: BTreeSet<String> = files
        .iter()
        .flat_map(|(file, text)| mounted(file, text))
        .collect();
    files
        .keys()
        .filter(|file| file.as_str() != "main.rs")
        .filter(|file| !mounts.contains(*file) && !declared(files, file))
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
    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn a_test_file_no_module_file_declares_is_reported_at_any_depth() {
    let tree: BTreeMap<String, String> = [
        (
            "main.rs",
            "mod check;\n#[cfg(unix)]\nmod yard;\n#[path = \"support/oracle.rs\"]\nmod oracle;\n",
        ),
        ("check.rs", ""),
        ("fmt.rs", ""),
        ("yard/mod.rs", "//! Yard.\n\npub mod codex;\nmod page;\n"),
        ("yard/codex.rs", "mod guards;\n"),
        ("yard/codex/guards.rs", ""),
        ("yard/codex/usage.rs", ""),
        ("yard/page.rs", ""),
        ("yard/serve.rs", ""),
        ("support/oracle.rs", ""),
    ]
    .into_iter()
    .map(|(file, text)| (file.to_owned(), text.to_owned()))
    .collect();
    assert_eq!(
        undeclared(&tree),
        ["fmt.rs", "yard/codex/usage.rs", "yard/serve.rs"]
    );
}
