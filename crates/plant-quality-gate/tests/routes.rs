//! Guards over the path map, on this repository: each crate's directory has its package's name,
//! each changed path selects `loft-cli`, and each repository path that a crate's test sources
//! read selects that crate's tests.

use std::collections::BTreeSet;

use plant_quality_gate::selection::{LOFT_CLI, select};

use crate::workspace::{dependents, manifests, package_name, reads, root, selected};

fn one(path: &str) -> BTreeSet<String> {
    BTreeSet::from([path.to_owned()])
}

#[test]
fn each_directory_under_crates_has_the_name_of_the_package_that_it_holds() {
    let manifests = manifests();
    assert!(manifests.len() >= 9, "the crates are found");
    for (dir, manifest) in manifests {
        assert_eq!(
            package_name(&manifest).as_deref(),
            Some(dir.as_str()),
            "crates/{dir}"
        );
    }
}

#[test]
fn each_changed_path_selects_at_least_the_tests_of_loft_cli() {
    let root = root();
    let dependents = dependents();
    let mut paths: Vec<String> = manifests()
        .into_keys()
        .map(|name| format!("crates/{name}/src/lib.rs"))
        .collect();
    paths.extend(
        [
            "README.md",
            "docs/commands.md",
            "changes/x.md",
            ".github/workflows/ci.yml",
            "plugins/claude/loft/loft.ts",
            "spec/loftspec.yaml",
            "Cargo.lock",
        ]
        .map(str::to_owned),
    );
    for path in paths {
        let crates = selected(&select(&root, &one(&path)), &dependents);
        assert!(crates.contains(LOFT_CLI), "{path} selects {crates:?}");
    }
}

#[test]
fn each_repository_path_that_a_crate_s_test_sources_read_selects_the_tests_of_that_crate() {
    let root = root();
    let dependents = dependents();
    let reads = reads();
    assert!(
        reads["plant-quality-gate"]
            .iter()
            .any(|(path, _)| path == ".github/workflows/ci.yml"),
        "the scan finds the gate's own read of CI: {:?}",
        reads["plant-quality-gate"]
    );
    for (name, paths) in reads {
        for (path, source) in paths {
            let crates = selected(&select(&root, &one(&path)), &dependents);
            assert!(
                crates.contains(&name),
                "{source} reads `{path}`, which selects {crates:?} and not {name}"
            );
        }
    }
}
