//! The `yard` skill's package for a host with a Yard adapter (the Feature "Compose the Yard
//! skill"): its `SKILL.md`, the shared workflow followed by the host's adaptation, and beside it
//! the shared references, each followed by the host's file of the same name, then the host's
//! references of its own. A package whose `SKILL.md` and references do not link one to one is
//! refused.

use std::collections::BTreeSet;

use super::compose::{ComposeError, Files, find};

/// The `yard` package whose host adaptation is the files `adaptation` of `source`, one after the
/// other: a host's own and those it shares with a like host. The references of each lie in the
/// folder of its path without `.md`.
///
/// # Errors
///
/// [`ComposeError::Missing`] for a source without the shared workflow or the adaptation, and
/// [`ComposeError::Unlinked`] or [`ComposeError::Dangling`] for a package whose `SKILL.md` and
/// references do not link one to one.
pub fn compose(
    adaptation: &[&'static str],
    source: &[(&str, &str)],
) -> Result<Files, ComposeError> {
    let mut skill_md = find(source, "SKILL.md")?.to_owned();
    let mut folders = vec!["references/".to_owned()];
    for path in adaptation {
        skill_md.push('\n');
        skill_md.push_str(find(source, path)?);
        folders.push(format!("{}/", path.trim_end_matches(".md")));
    }
    let mut files = vec![("SKILL.md".to_owned(), skill_md)];
    for folder in &folders {
        for (path, text) in source {
            let Some(name) = path.strip_prefix(folder.as_str()) else {
                continue;
            };
            let name = format!("references/{name}");
            match files.iter_mut().find(|(each, _)| *each == name) {
                Some((_, shared)) => {
                    shared.push('\n');
                    shared.push_str(text);
                }
                None => files.push((name, (*text).to_owned())),
            }
        }
    }
    linked(&files)?;
    Ok(files)
}

/// Refuses a package whose `SKILL.md`, its first file, leaves a reference unlinked or links one
/// the package does not hold.
fn linked(files: &Files) -> Result<(), ComposeError> {
    let held: BTreeSet<&str> = files[1..].iter().map(|(path, _)| path.as_str()).collect();
    let links: BTreeSet<&str> = files[0]
        .1
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split([')', ' ', '#']).next())
        .map(|target| target.trim_start_matches("./"))
        .filter(|target| target.starts_with("references/"))
        .collect();
    if let Some(path) = held.difference(&links).next() {
        return Err(ComposeError::Unlinked((*path).to_owned()));
    }
    if let Some(path) = links.difference(&held).next() {
        return Err(ComposeError::Dangling((*path).to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::compose;
    use crate::project::skill::compose::ComposeError;

    const ROUTER: &str = "shared [w](references/waves.md) [u](references/usage.md)\n";

    #[test]
    fn a_yard_skill_md_is_the_shared_workflow_a_blank_line_and_its_host_adaptation() {
        let source = [
            ("SKILL.md", "shared\n"),
            ("agents/claude.md", "claude\n"),
            ("agents/codex.md", "codex\n"),
        ];
        assert_eq!(
            compose(&["agents/codex.md"], &source),
            Ok(vec![(
                "SKILL.md".to_owned(),
                "shared\n\ncodex\n".to_owned()
            )])
        );
    }

    #[test]
    fn an_adaptation_two_hosts_share_follows_each_host_s_own_with_the_references_of_both() {
        let source = [
            (
                "SKILL.md",
                "shared [w](references/waves.md) [o](references/own.md)\n",
            ),
            ("agents/pair-one.md", "one\n"),
            ("agents/pair-one/own.md", "own\n"),
            ("agents/pair-two.md", "two\n"),
            ("agents/pair-two/own.md", "the other's\n"),
            ("agents/pair.md", "both\n"),
            ("agents/pair/waves.md", "both waves\n"),
            ("references/waves.md", "waves\n"),
        ];
        let files = compose(&["agents/pair-one.md", "agents/pair.md"], &source).unwrap();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let skill_md = "shared [w](references/waves.md) [o](references/own.md)\n\none\n\nboth\n";
        assert_eq!(
            files,
            [
                ("SKILL.md", skill_md),
                ("references/waves.md", "waves\n\nboth waves\n"),
                ("references/own.md", "own\n"),
            ]
        );
    }

    #[test]
    fn a_yard_source_without_the_adaptation_does_not_compose() {
        let source = [("SKILL.md", "shared\n")];
        assert_eq!(
            compose(&["agents/claude.md"], &source),
            Err(ComposeError::Missing("agents/claude.md"))
        );
    }

    #[test]
    fn a_yard_package_holds_the_shared_references_and_its_own_host_s_alone() {
        let source = [
            ("SKILL.md", ROUTER),
            ("agents/claude.md", "claude\n"),
            ("agents/claude/plan-mode.md", "plan mode\n"),
            ("agents/codex.md", "codex\n"),
            ("agents/codex/usage.md", "usage\n"),
            ("references/waves.md", "waves\n"),
        ];
        let paths: Vec<String> = compose(&["agents/codex.md"], &source)
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(
            paths,
            ["SKILL.md", "references/waves.md", "references/usage.md"]
        );
    }

    #[test]
    fn a_host_reference_named_as_a_shared_one_follows_it_after_a_line_break() {
        let source = [
            ("SKILL.md", "shared [w](references/waves.md)\n"),
            ("agents/codex.md", "codex\n"),
            ("agents/codex/waves.md", "host waves\n"),
            ("references/waves.md", "waves\n"),
        ];
        let package = compose(&["agents/codex.md"], &source).unwrap();
        assert_eq!(
            package[1],
            (
                "references/waves.md".to_owned(),
                "waves\n\nhost waves\n".to_owned()
            )
        );
    }

    #[test]
    fn a_package_whose_skill_md_and_references_do_not_link_one_to_one_does_not_compose() {
        let unlinked = [
            ("SKILL.md", "shared\n"),
            ("agents/codex.md", "codex\n"),
            ("references/waves.md", "waves\n"),
        ];
        let refused = compose(&["agents/codex.md"], &unlinked);
        assert_eq!(
            refused,
            Err(ComposeError::Unlinked("references/waves.md".to_owned()))
        );
        assert_eq!(
            refused.unwrap_err().to_string(),
            "`SKILL.md` does not link `references/waves.md`, which the package holds"
        );
        let dangling = [("SKILL.md", ROUTER), ("agents/codex.md", "codex\n")];
        assert_eq!(
            compose(&["agents/codex.md"], &dangling),
            Err(ComposeError::Dangling("references/usage.md".to_owned()))
        );
    }

    #[test]
    fn a_link_with_an_anchor_a_title_or_a_leading_dot_names_its_reference() {
        let source = [
            (
                "SKILL.md",
                "[a](./references/a.md) [b](references/b.md#part) [c](references/c.md \"C\")\n",
            ),
            ("agents/codex.md", "codex\n"),
            ("references/a.md", "a\n"),
            ("references/b.md", "b\n"),
            ("references/c.md", "c\n"),
        ];
        assert!(compose(&["agents/codex.md"], &source).is_ok());
    }

    /// The paths, from `root`, of every file under `folder`.
    fn files_under(root: &std::path::Path, folder: &std::path::Path) -> Vec<String> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(files_under(root, &path));
                continue;
            }
            let relative = path.strip_prefix(root).unwrap().to_string_lossy();
            files.push(relative.replace('\\', "/"));
        }
        files
    }

    /// Holds `source`, the embedded source of the skill `skill`, to list every file of the
    /// skill's folder, and to compose with each of `adaptations`, the files of one host's
    /// adaptation each.
    fn lists_every_file_and_composes(
        skill: &str,
        source: &[(&str, &str)],
        adaptations: &[&'static [&'static str]],
    ) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skill")
            .join(skill);
        let mut on_disk = files_under(&root, &root);
        on_disk.sort();
        let mut listed: Vec<String> = source.iter().map(|(path, _)| (*path).to_owned()).collect();
        listed.sort();
        assert_eq!(listed, on_disk, "{skill}");
        for adaptation in adaptations {
            let composed = compose(adaptation, source);
            assert!(composed.is_ok(), "{skill} {adaptation:?}: {composed:?}");
        }
    }

    #[test]
    fn the_embedded_yard_source_lists_every_file_of_the_source_and_composes_for_each_host() {
        let plugins = &crate::project::skill::package::PLUGINS;
        let adaptations: Vec<_> = plugins.iter().map(|plugin| plugin.yard).collect();
        lists_every_file_and_composes("yard", crate::project::skill::YARD_SOURCE, &adaptations);
    }

    #[test]
    fn the_embedded_assembly_source_lists_every_file_of_the_source_and_composes_for_claude_code() {
        lists_every_file_and_composes(
            "assembly",
            crate::project::skill::ASSEMBLY_SOURCE,
            &[&["agents/claude.md"]],
        );
    }
}
