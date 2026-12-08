//! Which tests a focused run selects from the branch's changed paths: by the crate a path lies
//! in and every crate that depends on it, by the crates whose tests read a path outside their
//! own, and every test for a path the map does not route.

use std::collections::BTreeSet;
use std::path::Path;

use crate::steps::Step;

/// The crate whose guards read each text file of the repository.
pub const LOFT_CLI: &str = "loft-cli";

/// The paths outside `crates/` that only `loft-cli`'s tests read, as prefixes from the top
/// directory.
pub const LOFT_CLI_PATHS: &[&str] = &[
    "docs/",
    "changes/",
    "scripts/",
    "plugins/",
    "npm/",
    "schemas/",
    ".github/",
    ".agents/",
    ".claude-plugin/",
];

/// The crates whose test sources read paths outside their own crate, by the prefix they read.
/// `loft-cli`'s guards read every crate's sources, and so the sources of a crate that no crate
/// depends on, as `loft-cli` itself would not be selected by them otherwise.
pub const READERS: &[(&str, &[&str])] = &[
    (".github/", &["loftspec", "plant-quality-gate"]),
    ("crates/loft-cli/", &["loftspec-store"]),
    ("crates/plant-quality-gate/", &[LOFT_CLI]),
];

/// The tests a run selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// No test: nothing changed.
    Nothing,
    /// Every test of the workspace.
    Workspace,
    /// The tests of each crate in `rdeps` and every crate that depends on it, and those of each
    /// crate in `packages`.
    Crates {
        rdeps: BTreeSet<String>,
        packages: BTreeSet<String>,
    },
}

impl Selection {
    /// The nextest filterset of the selection, when it selects part of the workspace.
    #[must_use]
    pub fn filterset(&self) -> Option<String> {
        let Self::Crates { rdeps, packages } = self else {
            return None;
        };
        let terms: Vec<String> = rdeps
            .iter()
            .map(|name| format!("rdeps({name})"))
            .chain(packages.iter().map(|name| format!("package({name})")))
            .collect();
        Some(terms.join(" | "))
    }
}

/// Where one changed path leads.
enum Route {
    /// Every test.
    Workspace,
    /// The crate's tests and those of every crate that depends on it.
    Crate(String),
    /// `loft-cli`'s tests.
    LoftCli,
}

/// Where `path` leads, from the repository's top directory `root`.
fn route(root: &Path, path: &str) -> Route {
    if let Some(rest) = path.strip_prefix("crates/")
        && let Some((name, _)) = rest.split_once('/')
        && root.join("crates").join(name).join("Cargo.toml").is_file()
    {
        return Route::Crate(name.to_owned());
    }
    let top_markdown = !path.contains('/')
        && Path::new(path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
    if top_markdown || LOFT_CLI_PATHS.iter().any(|prefix| path.starts_with(prefix)) {
        return Route::LoftCli;
    }
    Route::Workspace
}

/// The tests that `paths`, each from the repository's top directory `root`, select.
#[must_use]
pub fn select(root: &Path, paths: &BTreeSet<String>) -> Selection {
    if paths.is_empty() {
        return Selection::Nothing;
    }
    let mut rdeps = BTreeSet::new();
    let mut packages = BTreeSet::new();
    for path in paths {
        match route(root, path) {
            Route::Workspace => return Selection::Workspace,
            Route::Crate(name) => {
                rdeps.insert(name);
            }
            Route::LoftCli => {
                packages.insert(LOFT_CLI.to_owned());
            }
        }
        for (prefix, readers) in READERS {
            if path.starts_with(prefix) {
                packages.extend(readers.iter().map(|name| (*name).to_owned()));
            }
        }
    }
    Selection::Crates { rdeps, packages }
}

/// Whether a focused run with `paths` changed runs `step`: a step with trigger paths runs only
/// when a changed path lies under one of them.
#[must_use]
pub fn triggered(step: &Step, paths: &BTreeSet<String>) -> bool {
    step.triggers.is_empty()
        || paths
            .iter()
            .any(|path| step.triggers.iter().any(|prefix| path.starts_with(prefix)))
}
