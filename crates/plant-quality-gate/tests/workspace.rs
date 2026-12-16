//! The workspace as the guards over the path map read it: its crates, which crate depends on
//! which, and the repository paths each crate's test sources read.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use plant_quality_gate::selection::Selection;

/// The repository's top directory.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Each crate's directory name and its manifest's text.
pub fn manifests() -> BTreeMap<String, String> {
    fs::read_dir(root().join("crates"))
        .unwrap()
        .filter_map(|entry| {
            let dir = entry.unwrap().path();
            let text = fs::read_to_string(dir.join("Cargo.toml")).ok()?;
            Some((dir.file_name()?.to_string_lossy().into_owned(), text))
        })
        .collect()
}

/// The value of the manifest's `[package]` `name`.
pub fn package_name(manifest: &str) -> Option<String> {
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[package]")
        .find_map(|line| line.trim().strip_prefix("name = "))
        .map(|name| name.trim_matches('"').to_owned())
}

/// The crates of the workspace that `manifest` names in any of its dependency tables.
fn dependencies(manifest: &str, crates: &BTreeSet<String>) -> BTreeSet<String> {
    let mut table = String::new();
    let mut found = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            line.clone_into(&mut table);
        } else if table.contains("dependencies")
            && let Some(name) = line.split(['=', '.', ' ']).next()
            && crates.contains(name)
        {
            found.insert(name.to_owned());
        }
    }
    found
}

/// Each crate, with every crate that depends on it, directly or through others, itself included.
pub fn dependents() -> BTreeMap<String, BTreeSet<String>> {
    let manifests = manifests();
    let crates: BTreeSet<String> = manifests.keys().cloned().collect();
    let depends: BTreeMap<String, BTreeSet<String>> = manifests
        .iter()
        .map(|(name, text)| (name.clone(), dependencies(text, &crates)))
        .collect();
    crates
        .iter()
        .map(|target| {
            let mut reached = BTreeSet::from([target.clone()]);
            loop {
                let more: BTreeSet<String> = depends
                    .iter()
                    .filter(|(name, on)| {
                        !reached.contains(*name) && on.iter().any(|dep| reached.contains(dep))
                    })
                    .map(|(name, _)| name.clone())
                    .collect();
                if more.is_empty() {
                    break;
                }
                reached.extend(more);
            }
            (target.clone(), reached)
        })
        .collect()
}

/// The crates whose tests `selection` runs, with `dependents` as [`dependents`] gives them.
pub fn selected(
    selection: &Selection,
    dependents: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    match selection {
        Selection::Workspace => dependents.keys().cloned().collect(),
        Selection::Crates { rdeps, packages } => rdeps
            .iter()
            .flat_map(|name| dependents[name].iter().cloned())
            .chain(packages.iter().cloned())
            .collect(),
    }
}

/// The Rust sources under `dir`, at any depth.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    found
}

/// The text between each pair of double quotes in `text` that holds no escape and no space, as
/// a path does.
fn literals(text: &str) -> Vec<&str> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|literal| !literal.contains(['\\', '\n', ' ']))
        .collect()
}

/// Whether a source reads files from the repository's top directory: it climbs from its crate's
/// manifest, or joins paths to the free function `workspace()` or `root()` that names the top.
fn reads_the_repository(text: &str) -> bool {
    (text.contains("CARGO_MANIFEST_DIR") && text.contains(".."))
        || calls(text, "workspace().join")
        || calls(text, "root().join")
}

/// Whether `text` holds `call` as a call of a free function, not of a method or a longer name.
fn calls(text: &str, call: &str) -> bool {
    text.match_indices(call).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !(before == '.' || before == '_' || before.is_alphanumeric()))
    })
}

/// The test sources of the crate in `dir`, each with its text: its integration tests, each
/// source of its own under a directory named `tests`, and each other source that holds a test.
pub fn test_sources(dir: &Path) -> Vec<(PathBuf, String)> {
    sources(&dir.join("tests"))
        .into_iter()
        .chain(sources(&dir.join("src")))
        .filter_map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let in_tests = path
                .strip_prefix(dir)
                .unwrap()
                .components()
                .any(|part| part.as_os_str() == "tests");
            (in_tests || text.contains("#[test]")).then_some((path, text))
        })
        .collect()
}

/// The repository paths that `text` names, outside the crate whose directory is `own`: literals
/// whose first part is an entry of the top directory in `entries`, a file or a path within one;
/// and, in a source that climbs from its crate's manifest, each literal that climbs, `..` or
/// `/..` and on, to a path below the top directory, a directory ending in `/`. A climb to the top
/// directory itself reads nothing: the paths joined to it are literals of their own.
fn named_paths(root: &Path, text: &str, entries: &BTreeSet<String>, own: &str) -> Vec<String> {
    let climbs = text.contains("CARGO_MANIFEST_DIR");
    literals(text)
        .into_iter()
        .filter_map(|literal| {
            if climbs && literal.trim_start_matches('/').starts_with("..") {
                return climbed(root, own, literal)
                    .filter(|path| !path.is_empty() && !path.starts_with(own));
            }
            let (first, rest) = literal.split_once('/').unwrap_or((literal, ""));
            (entries.contains(first)
                && (!rest.is_empty() || first.contains('.'))
                && !literal.starts_with(own))
            .then(|| literal.to_owned())
        })
        .collect()
}

/// The repository path that `literal`, joined to the directory `own` of a crate, names: a
/// directory of the tree at `root` with a trailing `/`, the top directory as empty; none where it
/// climbs above the top directory.
fn climbed(root: &Path, own: &str, literal: &str) -> Option<String> {
    let mut parts: Vec<&str> = own.split('/').filter(|part| !part.is_empty()).collect();
    for part in literal.split('/').filter(|part| !part.is_empty()) {
        if part == ".." {
            parts.pop()?;
        } else {
            parts.push(part);
        }
    }
    let path = parts.join("/");
    Some(if !path.is_empty() && root.join(&path).is_dir() {
        format!("{path}/")
    } else {
        path
    })
}

/// Each crate, with the repository paths outside it that its test sources name, each with the
/// source that names it.
pub fn reads() -> BTreeMap<String, BTreeSet<(String, String)>> {
    let root = root();
    let ignored = ["target", ".git", ".yard", ".loft"];
    let entries: BTreeSet<String> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !ignored.contains(&name.as_str()))
        .collect();
    let mut reads = BTreeMap::new();
    for name in manifests().into_keys() {
        let own = format!("crates/{name}/");
        let mut found = BTreeSet::new();
        let sources = test_sources(&root.join("crates").join(&name));
        for (path, text) in sources
            .into_iter()
            .filter(|(_, text)| reads_the_repository(text))
        {
            let source = path.strip_prefix(&root).unwrap().display().to_string();
            for path in named_paths(&root, &text, &entries, &own) {
                found.insert((path, source.clone()));
            }
        }
        reads.insert(name, found);
    }
    reads
}
