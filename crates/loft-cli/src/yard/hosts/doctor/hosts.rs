//! Report the available settings and manifests separately from native hook approval, whether
//! Claude Code shows a session the Loft mod's Yard tools ([`tools`]) and whether the session's
//! events are recorded ([`events`]).
mod claude;
mod events;
mod tools;
use super::{Report, VERSION, safe_version};
use crate::machine::environment::directory;
use crate::machine::launcher;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn loft_source(name: &str) -> bool {
    name.strip_prefix("loft@").is_some_and(|s| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.len() <= 100
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

/// Checks the hosts' plugins and settings for the working directory `cwd`, and the launcher, then
/// whether the Claude Code `session`, where one is named, sees Yard's tools and has its events
/// recorded; the Codex plugins' data directories.
pub(super) fn inspect(
    report: &mut Report,
    (cwd, session): (&Path, Option<&str>),
    codex: Option<&Path>,
) -> BTreeSet<PathBuf> {
    let (roots, needs_path) = if let Some(home) = codex {
        codex_plugins(report, home)
    } else {
        report.unknown("codex-plugin");
        (BTreeSet::new(), false)
    };
    let launch = if let Some(home) = directory("CLAUDE_CONFIG_DIR", ".claude") {
        claude::inspect(report, cwd, &home)
    } else {
        report.unknown("claude-plugin");
        claude::Launch::default()
    };
    inspect_launcher(report, cwd, needs_path, &launch);
    tools::inspect(report, cwd, session);
    events::inspect(report, session);
    roots
}

fn inspect_launcher(report: &mut Report, cwd: &Path, codex_enabled: bool, claude: &claude::Launch) {
    let (located, found) = launcher::inspect(cwd);
    let fallback = located.is_none() && matches!(found, Ok(None)) && launcher::cargo_fallback();
    let path = located.as_ref().map_or_else(
        || "loft on PATH (exact path unknown)".to_owned(),
        |p| p.display().to_string(),
    );
    if claude.custom {
        report.note(
            "claude-launcher",
            "custom",
            "Claude has a custom loftCommand. Inspect its version separately.",
        );
    }
    if fallback && (!claude.custom || claude.default_enabled) {
        report.note(
            "claude-launcher",
            "fallback",
            "Claude can use the Loft executable in Cargo’s bin directory. Check its version there.",
        );
    }
    let required = codex_enabled || (claude.default_enabled && !fallback);
    match found {
        Ok(Some(version)) => {
            let version = version.strip_prefix("loft ").and_then(safe_version);
            version_check(report, "path", &path, version);
            if required
                && let Some(v) = version.and_then(super::Version::parse)
                && Some(v) < super::Version::parse("2.3.0-alpha.0")
            {
                let action = "An enabled plugin needs Yard commands unavailable in this launcher. Update Loft on PATH.";
                report.fault("launcher", "incompatible", action);
            }
        }
        Ok(None) => {
            let (state, message) = if located.is_some() {
                (
                    "failed",
                    format!("{path} failed its version check. Repair the launcher on PATH."),
                )
            } else {
                ("missing","No usable loft on the hook search path. Check your host launcher or install Loft on PATH.".to_owned())
            };
            if required {
                report.fault("path", state, message);
            } else {
                report.note("path", state, message);
            }
        }
        Err(_) => report.note(
            "path",
            "unknown",
            format!("{path}. Cannot verify the launcher version."),
        ),
    }
}

fn version_check(report: &mut Report, check: &'static str, source: &str, version: Option<&str>) {
    match version {
        Some(v) if v == VERSION => report.note(check, "installed", format!("{source} {v}")),
        Some(v) => {
            let mismatch = format!("{source} {v} differs from Loft {VERSION}.");
            let step = "Update the plugin and launcher together. Older launchers can ignore a deliberate stop.";
            report.note(check, "mismatch", format!("{mismatch} {step}"));
        }
        None => report.note(
            check,
            "unknown",
            format!("{source} has no readable version."),
        ),
    }
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn enabled(report: &mut Report, check: &'static str, name: &str, value: Option<bool>) {
    let state = match value {
        Some(true) => "enabled",
        Some(false) => "disabled",
        None => "unknown",
    };
    report.note(check, state, name);
}

fn has_handler(events: &serde_json::Map<String, Value>, codex: bool) -> bool {
    events
        .iter()
        .filter(|(event, _)| match event.as_str() {
            "SessionStart" | "SessionEnd" | "UserPromptSubmit" | "PreToolUse" | "PostToolUse"
            | "Stop" | "SubagentStart" | "PostCompact" => true,
            "Interrupt" | "SubagentStop" | "PostModelRequest" => codex,
            "PermissionRequest" | "PostToolUseFailure" => !codex,
            _ => false,
        })
        .filter_map(|(_, v)| v.as_array())
        .flatten()
        .filter_map(|group| group["hooks"].as_array())
        .flatten()
        .any(|h| {
            h["type"] == "command" && h["command"].as_str().is_some_and(|s| !s.trim().is_empty())
        })
}

fn definition(report: &mut Report, check: &'static str, name: &str, install: &Path) {
    let path = install.join("hooks/hooks.json");
    let state = match read(&path) {
        Some(config)
            if config["hooks"]
                .as_object()
                .is_some_and(|events| has_handler(events, check == "codex-definitions")) =>
        {
            "configured"
        }
        _ if !path.exists() => "missing",
        _ => "unknown",
    };
    report.note(check, state, format!("{name} hook definitions."));
}

fn dirs(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

fn codex_plugins(report: &mut Report, home: &Path) -> (BTreeSet<PathBuf>, bool) {
    let config = fs::read_to_string(home.join("config.toml"))
        .ok()
        .and_then(|s| toml_edit::Document::parse(s).ok());
    let plugins = config
        .as_ref()
        .and_then(|c| c.get("features"))
        .and_then(|f| f.get("plugins"))
        .and_then(toml_edit::Item::as_bool);
    enabled(
        report,
        "codex-plugins-setting",
        "Codex features.plugins",
        plugins,
    );
    let setting = config
        .as_ref()
        .and_then(|c| c.get("features"))
        .and_then(|f| f.get("hooks"))
        .and_then(toml_edit::Item::as_bool);
    enabled(
        report,
        "codex-hooks-setting",
        "Codex features.hooks",
        setting,
    );
    let configured = config
        .as_ref()
        .and_then(|c| c.get("plugins"))
        .and_then(toml_edit::Item::as_table_like);
    let cache = home.join("plugins/cache");
    let mut names = BTreeSet::new();
    if let Some(table) = configured {
        names.extend(
            table
                .iter()
                .map(|(name, _)| name.to_owned())
                .filter(|name| loft_source(name)),
        );
    }
    for source in dirs(&cache) {
        if source.join("loft").is_dir()
            && let Some(s) = source.file_name().and_then(|s| s.to_str())
        {
            let name = format!("loft@{s}");
            if loft_source(&name) {
                names.insert(name);
            }
        }
    }
    if names.is_empty() {
        report.unknown("codex-plugin");
    }
    let mut roots = BTreeSet::new();
    let mut active_plugin = false;
    for name in names {
        roots.insert(
            home.join("plugins/data")
                .join(format!("loft-{}", &name[5..])),
        );
        let active = configured
            .and_then(|table| table.get(&name))
            .and_then(|s| s.get("enabled"))
            .and_then(toml_edit::Item::as_bool);
        enabled(report, "codex-enabled", &name, active);
        active_plugin |= active == Some(true);
        codex_installation(report, &cache, &name);
    }
    (
        roots,
        active_plugin && setting != Some(false) && plugins != Some(false),
    )
}

fn codex_installation(report: &mut Report, cache: &Path, name: &str) {
    let mut versions = dirs(&cache.join(&name[5..]).join("loft"));
    versions.sort();
    if versions.len() != 1 {
        report.note(
            "codex-plugin",
            "unknown",
            format!("{name} has no unique cached version."),
        );
        return;
    }
    let path = &versions[0];
    let manifest = read(&path.join("plugin.json"));
    let version = manifest
        .as_ref()
        .and_then(|v| v["version"].as_str())
        .and_then(safe_version);
    version_check(report, "codex-plugin", name, version);
    if manifest.as_ref().is_some_and(|m| {
        m.get("$schema").is_none()
            && matches!(
                m["hooks"].as_str(),
                Some("./hooks/hooks.json" | "hooks/hooks.json")
            )
    }) {
        definition(report, "codex-definitions", name, path);
    } else {
        report.note(
            "codex-definitions",
            "unknown",
            format!("{name} has no verified native hooks manifest."),
        );
    }
}
