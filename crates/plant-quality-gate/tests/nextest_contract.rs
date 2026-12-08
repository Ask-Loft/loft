//! What the focused run relies on from real `cargo nextest`, checked on demand: `rdeps()` of a
//! crate selects the tests of each crate that depends on it, through a dev-dependency too. It
//! builds the workspace's tests, so it runs only when asked:
//! `cargo nextest run -p plant-quality-gate --run-ignored only -E 'test(/nextest_contract/)'`.

use std::collections::BTreeSet;
use std::process::Command;

use crate::workspace::root;

#[test]
#[ignore = "builds every test of the workspace; run on demand"]
fn rdeps_of_a_crate_selects_the_crates_that_depend_on_it_through_a_dev_dependency() {
    let output = Command::new(env!("CARGO"))
        .args(["nextest", "list", "--workspace", "--message-format", "json"])
        .args(["-E", "rdeps(software-plant)"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let listing = String::from_utf8(output.stdout).unwrap();
    let selected: BTreeSet<&str> = ["loft-ports", "loftspec-store", "yardlog-store", "loft-cli"]
        .into_iter()
        .filter(|name| listing.contains(&format!("\"package-name\":\"{name}\"")))
        .collect();
    assert_eq!(selected.len(), 4, "{selected:?}");
}
