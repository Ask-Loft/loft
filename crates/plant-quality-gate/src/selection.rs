//! Which tests a focused run selects from the branch's changed paths: by the crate a path lies
//! in and every crate that depends on it, by the crates whose tests read a path outside their
//! own, and every test for a path the map does not route.

use std::collections::BTreeSet;
use std::fs;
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

/// The crates whose test sources read paths outside their own crate, by the start and the end of
/// the paths they read. The gate's guards read every crate's manifest and test sources, and the
/// Software Plant's guard every crate's manifest, for a published crate that depends on a crate
/// of the Plant. The simulators' guard of `loftspec-store` reads each simulator's contract suite,
/// where a crate it does not depend on holds one.
const READERS: &[(&str, &str, &[&str])] = &[
    (".github/", "", &["loftspec", "plant-quality-gate"]),
    ("crates/", "", &["plant-quality-gate"]),
    ("crates/", "/Cargo.toml", &["software-plant"]),
    ("crates/loft-cli/", "", &["loftspec-store"]),
    (
        "crates/plant-unused-exports/tests/contract.rs",
        "",
        &["loftspec-store"],
    ),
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

/// The members of the workspace whose manifest lies in `root`, as its `members` list names
/// them; none where it has no manifest.
fn members(root: &Path) -> BTreeSet<String> {
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let Some((_, after)) = manifest.split_once("members") else {
        return BTreeSet::new();
    };
    let list = after.split_once(']').map_or(after, |(list, _)| list);
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Where `path` leads, with the workspace's `members`.
fn route(members: &BTreeSet<String>, path: &str) -> Route {
    if let Some(rest) = path.strip_prefix("crates/")
        && let Some((name, _)) = rest.split_once('/')
        && members.contains(&format!("crates/{name}"))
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
    let members = members(root);
    for path in paths {
        match route(&members, path) {
            Route::Workspace => return Selection::Workspace,
            Route::Crate(name) => {
                rdeps.insert(name);
            }
            Route::Readers => {}
        }
        for (start, end, readers) in READERS {
            if path.starts_with(start) && path.ends_with(end) {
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
