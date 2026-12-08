//! Which tests a focused run selects from the branch's changed paths: by the crate a path lies
//! in and every crate that depends on it, by the crates whose tests read a path outside their
//! own, and every test for a path the map does not route.

use std::collections::BTreeSet;
use std::path::Path;

use crate::steps::Step;

/// The crate whose guards read each text file of the repository, so that every changed path
/// selects its tests.
pub const LOFT_CLI: &str = "loft-cli";

/// The paths outside `crates/` that only the tests of `loft-cli` and of the crates in
/// [`READERS`] read, as prefixes from the top directory.
const LOFT_CLI_PATHS: &[&str] = &[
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
/// The gate's guards read every crate's manifest and test sources.
const READERS: &[(&str, &[&str])] = &[
    (".github/", &["loftspec", "plant-quality-gate"]),
    ("crates/", &["plant-quality-gate"]),
    ("crates/loft-cli/", &["loftspec-store"]),
];

/// The tests a run selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Every test of the workspace.
    Workspace,
    /// The tests of each crate in `rdeps` and every crate that depends on it, and those of each
    /// crate in `packages`, which always holds `loft-cli`.
    Crates {
        rdeps: BTreeSet<String>,
        packages: BTreeSet<String>,
    },
}

impl Selection {
    /// The nextest filterset of the selection, when it selects part of the workspace.
    #[must_use]
    pub(crate) fn filterset(&self) -> Option<String> {
        let Self::Crates { rdeps, packages } = self else {
            return None;
        };
        let terms: Vec<String> = rdeps
            .iter()
            .map(|name| format!("rdeps({name})"))
            .chain(
                packages
                    .iter()
                    .filter(|name| !rdeps.contains(*name))
                    .map(|name| format!("package({name})")),
            )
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
    /// No crate beyond `loft-cli` and the readers of the path.
    Readers,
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
        return Route::Readers;
    }
    Route::Workspace
}

/// The tests that `paths`, each from the repository's top directory `root`, select.
#[must_use]
pub fn select(root: &Path, paths: &BTreeSet<String>) -> Selection {
    let mut rdeps = BTreeSet::new();
    let mut packages = BTreeSet::from([LOFT_CLI.to_owned()]);
    for path in paths {
        match route(root, path) {
            Route::Workspace => return Selection::Workspace,
            Route::Crate(name) => {
                rdeps.insert(name);
            }
            Route::Readers => {}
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
pub(crate) fn triggered(step: &Step, paths: &BTreeSet<String>) -> bool {
    step.triggers.is_empty()
        || paths
            .iter()
            .any(|path| step.triggers.iter().any(|prefix| path.starts_with(prefix)))
}
