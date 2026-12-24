//! The `loft-spec` skill (the Agent Skill Product): its host-neutral source, embedded in `loft`,
//! composed for each agent host and written into a project by `loft skill install` and
//! `loft init`, which also enable the Claude Code plugin `loft@ask-loft` beside it unless
//! `--no-plugin` is given. `loft skill package` writes the plugins' packages from it, and from
//! the sources of the `yard`, `yard-page` and `assembly` skills beside it.

mod compose;
mod discovery;
mod hosts;
pub mod package;
pub mod server;
mod settings;
mod write;
mod yard;

use std::path::Path;
use std::{fmt, io};

use serde_json::json;

use super::setup;
use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::stop::Stop;

use compose::Host;
pub use hosts::Hosts;
pub use settings::Enabled;
use settings::SETTINGS;

/// The schema `--format json` writes to, by name and version (RQ-156).
const SCHEMA: &str = "loft-skill/2";

/// A skill's source, each file by its path under `skill/<skill>/`, embedded in the binary.
macro_rules! source {
    ($skill:literal: $($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../../../skill/", $skill, "/", $path)))),*]
    };
}

const SOURCE: &[(&str, &str)] = source![
    "loft-spec":
    "SKILL.md",
    "agents/claude/claude-host.md",
    "agents/claude/frontmatter.yaml",
    "agents/claude/route.md",
    "agents/openai.yaml",
    "references/adopting-an-openspec-project.md",
    "references/changing-a-specified-product.md",
    "references/choosing-the-next-change.md",
    "references/format.md",
    "references/lint-findings.md",
    "references/new-document.md",
    "references/publishing-and-merging.md",
    "references/reconciling.md",
    "references/reviewing.md",
    "references/the-loop.md",
    "references/writing-rules.md",
];

/// The `yard` skill's source: its shared workflow and references, and each host's adaptation
/// and its own references.
const YARD_SOURCE: &[(&str, &str)] = source![
    "yard":
    "SKILL.md",
    "agents/claude.md",
    "agents/claude/planning.md",
    "agents/claude/specification.md",
    "agents/claude/waves.md",
    "agents/codex.md",
    "agents/codex/planning.md",
    "agents/codex/usage.md",
    "agents/codex/waves.md",
    "agents/codex/worktrees-and-delegation.md",
    "agents/github-copilot.md",
    "agents/github-copilot/planning.md",
    "agents/github-copilot/waves.md",
    "agents/github-copilot/worktrees-and-delegation.md",
    "agents/grok-build-tui.md",
    "agents/grok-build.md",
    "agents/grok.md",
    "agents/grok/planning.md",
    "agents/grok/waves.md",
    "agents/grok/worktrees-and-delegation.md",
    "agents/revisions.md",
    "references/planning.md",
    "references/specification.md",
    "references/waves.md",
    "references/worktrees-and-delegation.md",
];

/// The `yard-page` skill's source, which a host with no command of its own for the Yard page
/// carries as it is.
const YARD_PAGE_SOURCE: &[(&str, &str)] = source!["yard-page": "SKILL.md"];

/// The `assembly` skill's source: its shared workflow and references, and each host's adaptation
/// and its parts of the references, composed as the `yard` skill is.
const ASSEMBLY_SOURCE: &[(&str, &str)] = source![
    "assembly":
    "SKILL.md",
    "agents/claude.md",
    "agents/claude/following-the-base.md",
    "agents/claude/split-features.md",
    "references/following-the-base.md",
    "references/split-features.md",
];

/// A skill directory that could not be written.
#[derive(Debug)]
pub struct SkillError {
    directory: &'static str,
    error: io::Error,
}

impl fmt::Display for SkillError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { directory, error } = self;
        if *directory == SETTINGS {
            write!(formatter, "{directory}: cannot enable the plugin: {error}")
        } else {
            write!(formatter, "{directory}: cannot write the skill: {error}")
        }
    }
}

/// Whether writing the skill enables the plugin beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Plugin {
    Enable,
    /// `--no-plugin`: `.claude/settings.json` is neither read nor written.
    Leave,
}

/// What writing the skill wrote: the skill directories, and what it did to the settings, if it
/// enabled the plugin.
pub struct Installed {
    pub skills: Vec<&'static str>,
    pub preserved: Vec<&'static str>,
    pub settings: Option<Enabled>,
}

/// Writes each host's package into its directory under `root`, one after the other, then
/// enables the plugin in `.claude/settings.json` where `plugin` says so, and names what it
/// wrote.
///
/// # Errors
///
/// A directory or the settings file that cannot be written; one not yet reached is left as it
/// was.
pub fn install(root: &Path, plugin: Plugin) -> Result<Installed, SkillError> {
    install_for(root, Hosts::All, plugin)
}

/// Installs only the selected hosts, preserving the repository's live source link.
fn install_for(root: &Path, hosts: Hosts, plugin: Plugin) -> Result<Installed, SkillError> {
    let destinations = hosts
        .selected()
        .iter()
        .map(|&host| {
            discovery::preserved(root, host)
                .map(|preserved| (host, preserved))
                .map_err(|error| SkillError {
                    directory: host.directory(),
                    error,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut written = Vec::new();
    let mut preserved = Vec::new();
    for (host, linked) in destinations {
        if linked {
            preserved.push(host.directory());
            continue;
        }
        // The source is embedded, and its tests compose it for every host.
        let files = compose::compose(Some(host), SOURCE).expect("the embedded skill composes");
        let directory = host.directory();
        write::replace(&root.join(directory), &files)
            .map_err(|error| SkillError { directory, error })?;
        written.push(directory);
    }
    let settings = match (plugin, hosts.includes_claude()) {
        (Plugin::Enable, true) => Some(settings::enable(root).map_err(|error| SkillError {
            directory: SETTINGS,
            error,
        })?),
        _ => None,
    };
    Ok(Installed {
        skills: written,
        preserved,
        settings,
    })
}

/// Whether each host's package of the skill lies under `root`.
pub fn installed(root: &Path) -> bool {
    Host::ALL
        .iter()
        .all(|host| root.join(host.directory()).join("SKILL.md").is_file())
}

/// Prints the line for each skill directory written and for the settings, then asks for what
/// was written to be committed (Writing the skill).
pub fn report(installed: &Installed) {
    for directory in &installed.preserved {
        outln!("unchanged {directory} (repository source link)");
    }
    for directory in &installed.skills {
        outln!("installed {directory}");
    }
    let mut written: Vec<&str> = installed.skills.clone();
    match installed.settings {
        Some(Enabled::Written) => {
            outln!(
                "enabled the Claude Code plugin {} in {SETTINGS}",
                settings::PLUGIN
            );
            written.push(SETTINGS);
        }
        Some(Enabled::Unchanged) | None => {}
        Some(Enabled::NotAnObject) => outln!("{}", settings::by_hand()),
    }
    if !installed.skills.is_empty() {
        ask_to_commit(&written);
    }
}

/// Asks for `written`, at least one path, to be committed.
fn ask_to_commit(written: &[&str]) {
    let (last, rest) = written.split_last().expect("a skill directory was written");
    let listed = if rest.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    outln!("commit {listed}, so that every clone's coding agents have the skill");
}

/// `loft skill install`: writes the skill into the current directory and names the directories
/// it wrote.
pub fn run(root: &Path, hosts: Hosts, plugin: Plugin, as_json: bool) -> Finished {
    match install_for(root, hosts, plugin) {
        Ok(installed) => {
            let setup = setup::report(root, installed.settings.is_some());
            if as_json {
                let fields = json!({ "skills": installed.skills, "setup": setup::json(&setup) });
                json::print(&json::result(SCHEMA, "installed", fields, Vec::new()));
            } else {
                report(&installed);
                setup::print(&setup);
            }
            Finished::success("installed")
        }
        Err(error) => Stop::one("install", error.to_string()).exit(SCHEMA, as_json),
    }
}
