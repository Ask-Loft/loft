//! The `yard` packages disclose their workflow in steps: each package's `SKILL.md` links every
//! file of its `references/`, each link names a file the package holds, and no package holds
//! another host's references.

use std::collections::BTreeSet;

use crate::yard_skill::references;

const SOURCE: &str = "crates/loft-cli/skill/yard";
/// Each host's package, and the folder of its own references in the source.
const PACKAGES: [(&str, &str); 2] = [
    ("plugins/claude/loft/skills/yard", "agents/claude"),
    ("plugins/codex/loft/skills/yard", "agents/codex"),
];

/// The names of the references `text` links as `](references/<name>)`.
fn linked(text: &str) -> BTreeSet<String> {
    text.split("](references/")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The names of the files of `folder` in the source, none where it has none.
fn host_references(folder: &str) -> BTreeSet<String> {
    std::fs::read_dir(crate::common::workspace().join(SOURCE).join(folder))
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn each_yard_package_links_every_reference_it_holds_and_holds_every_reference_it_links() {
    for (package, _) in PACKAGES {
        let skill_md =
            std::fs::read_to_string(crate::common::workspace().join(package).join("SKILL.md"))
                .unwrap();
        let held: BTreeSet<String> = references(package).into_iter().collect();
        assert!(!held.is_empty(), "{package} holds no references");
        assert_eq!(linked(&skill_md), held, "{package}");
    }
}

#[test]
fn no_yard_package_holds_another_host_s_references() {
    for (package, own) in PACKAGES {
        let held: BTreeSet<String> = references(package).into_iter().collect();
        assert!(host_references(own).is_subset(&held), "{package}");
        for (_, other) in PACKAGES.iter().filter(|(_, folder)| *folder != own) {
            let foreign = host_references(other);
            assert!(held.is_disjoint(&foreign), "{package} holds {foreign:?}");
        }
    }
}
