//! A base revision as the git simulator scripts it: the commit `git merge-base HEAD <revision>`
//! gives, holding a scratch tree's files as they are when the scenario is made, for the commands
//! that compare the tree with a base; and a monitoring declaration to add to such a tree.

use software_plant::GitScenario;

use super::{Scratch, tree};

/// Each file a tree holds beside its document, by its path under `spec/`, with two texts of it
/// that differ.
pub const COMPANIONS: [(&str, &str, &str); 2] = [
    (
        "lint.yaml",
        "rules:\n  - rule: SH-002\n    enabled: false\n",
        "rules:\n  - rule: SH-008\n    enabled: false\n",
    ),
    (
        "berth.yaml",
        DECLARATION,
        "sources:\n  - name: shelf\nevents:\n  - name: checkout\n",
    ),
];

/// The commit the base revision `develop` gives.
pub const COMMIT: &str = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";

/// The smallest monitoring declaration, `spec/berth.yaml`.
pub const DECLARATION: &str = "sources:\n  - name: shelf\nevents:\n  - name: search\n";

/// A clean repository on `feature` whose base for `develop` holds the tree as it now is.
pub fn based_on_now(scratch: &Scratch) -> GitScenario {
    based_on(scratch, "develop")
}

/// A clean repository on `feature` whose base for `revision` holds the tree as it now is.
pub fn based_on(scratch: &Scratch, revision: &str) -> GitScenario {
    let mut scenario = GitScenario::clean_on("feature").base(revision, COMMIT);
    for (number, (path, bytes)) in tree(&scratch.0).iter().enumerate() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let path = path.to_string();
        scenario = scenario.file_at(revision, &path, &format!("{number:040x}"), &text);
    }
    scenario
}
