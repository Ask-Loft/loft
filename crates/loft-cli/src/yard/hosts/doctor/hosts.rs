//! Report the available settings and manifests separately from native hook approval.
use super::{Report, VERSION, directory, safe_version};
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

pub(super) fn inspect(report: &mut Report, cwd: &Path, codex: Option<&Path>) {
    let (path, found) = launcher::inspect(cwd);
    let path = path.map_or_else(|| "loft on PATH".to_owned(), |p| p.display().to_string());
    match found {
        Ok(Some(version)) => version_check(
            report,
            "path",
            &path,
            version.strip_prefix("loft ").and_then(safe_version),
        ),
        Ok(None) => report.fault(
            "path",
            "missing",
            "No usable loft on the hook search path. Install Loft on PATH.",
        ),
        Err(_) => report.note(
            "path",
            "unknown",
            format!("{path}. Cannot verify the launcher version."),
        ),
    }
    if let Some(home) = directory("CLAUDE_CONFIG_DIR", ".claude") {
        claude(report, cwd, &home);
    } else {
        report.unknown("claude-plugin");
    }
    if let Some(home) = codex {
        codex_plugins(report, home);
    } else {
        report.unknown("codex-plugin");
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

fn definition(report: &mut Report, check: &'static str, name: &str, install: &Path) {
    let path = install.join("hooks/hooks.json");
    let state = match read(&path) {
        Some(config)
            if config["hooks"]
                .as_object()
                .is_some_and(|hooks| !hooks.is_empty()) =>
        {
            "configured"
        }
        _ if !path.exists() => "missing",
        _ => "unknown",
    };
    report.note(check, state, format!("{name} hook definitions."));
}

fn claude(report: &mut Report, cwd: &Path, home: &Path) {
    let settings = [
        home.join("settings.json"),
        cwd.join(".claude/settings.json"),
        cwd.join(".claude/settings.local.json"),
    ];
    let mut sources = Vec::new();
    for path in settings {
        if let Some(settings) = read(&path) {
            sources.push(settings);
        } else if path.exists() {
            report.unknown("claude-settings");
        }
    }
    for key in ["disableAllHooks", "allowManagedHooksOnly"] {
        if sources.iter().rev().find_map(|s| s[key].as_bool()) == Some(true) {
            report.note(
                "claude-hooks",
                "restricted",
                format!("{key} restricts hooks. Check Claude Code settings and managed policy."),
            );
        }
    }
    let registry = home.join("plugins/installed_plugins.json");
    let Some(installed) = read(&registry) else {
        report.unknown("claude-plugin");
        return;
    };
    let Some(plugins) = installed["plugins"].as_object() else {
        report.unknown("claude-plugin");
        return;
    };
    let mut found = false;
    for (name, entries) in plugins.iter().filter(|(k, _)| loft_source(k)) {
        for entry in entries.as_array().into_iter().flatten() {
            if entry["projectPath"]
                .as_str()
                .is_some_and(|p| !cwd.starts_with(p))
            {
                continue;
            }
            found = true;
            let active = sources
                .iter()
                .rev()
                .find_map(|s| s["enabledPlugins"][name].as_bool());
            enabled(report, "claude-enabled", name, active);
            let Some(path) = entry["installPath"]
                .as_str()
                .map(Path::new)
                .filter(|p| p.is_absolute() && p.is_dir())
            else {
                report.note(
                    "claude-plugin",
                    "missing",
                    format!("{name} has no accessible installation."),
                );
                continue;
            };
            let manifest = read(&path.join(".claude-plugin/plugin.json"));
            let version = manifest
                .as_ref()
                .and_then(|v| v["version"].as_str())
                .or_else(|| entry["version"].as_str())
                .and_then(safe_version);
            version_check(report, "claude-plugin", name, version);
            definition(report, "claude-definitions", name, path);
        }
    }
    if !found {
        report.note(
            "claude-plugin",
            "missing",
            "No matching Loft installation was listed.",
        );
    }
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

fn codex_plugins(report: &mut Report, home: &Path) {
    let config = fs::read_to_string(home.join("config.toml"))
        .ok()
        .and_then(|s| toml_edit::Document::parse(s).ok());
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
    for name in names {
        let active = configured
            .and_then(|table| table.get(&name))
            .and_then(|s| s.get("enabled"))
            .and_then(toml_edit::Item::as_bool);
        enabled(report, "codex-enabled", &name, active);
        let mut versions = dirs(&cache.join(&name[5..]).join("loft"));
        versions.sort();
        if versions.len() != 1 {
            report.note(
                "codex-plugin",
                "unknown",
                format!("{name} has no unique cached version."),
            );
            continue;
        }
        let path = &versions[0];
        let manifest = read(&path.join("plugin.json"));
        let version = manifest
            .as_ref()
            .and_then(|v| v["version"].as_str())
            .and_then(safe_version);
        version_check(report, "codex-plugin", &name, version);
        definition(report, "codex-definitions", &name, path);
    }
}
