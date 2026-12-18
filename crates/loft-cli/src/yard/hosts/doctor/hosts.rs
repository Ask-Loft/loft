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

pub(super) fn inspect(report: &mut Report, cwd: &Path, codex: Option<&Path>) -> BTreeSet<PathBuf> {
    let (roots, needs_path) = if let Some(home) = codex {
        codex_plugins(report, home)
    } else {
        report.unknown("codex-plugin");
        (BTreeSet::new(), false)
    };
    if let Some(home) = directory("CLAUDE_CONFIG_DIR", ".claude") {
        claude(report, cwd, &home);
    } else {
        report.unknown("claude-plugin");
    }
    inspect_launcher(report, cwd, needs_path);
    roots
}

fn inspect_launcher(report: &mut Report, cwd: &Path, codex_enabled: bool) {
    let (path, found) = launcher::inspect(cwd);
    let path = path.map_or_else(
        || "loft on PATH (exact path unknown)".to_owned(),
        |p| p.display().to_string(),
    );
    let custom = std::env::var_os("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND")
        .is_some_and(|s| !matches!(s.to_string_lossy().trim(), "" | "loft"));
    if custom {
        report.note(
            "claude-launcher",
            "custom",
            "Claude uses a custom loftCommand. Inspect its version separately.",
        );
    } else if matches!(found, Ok(None)) && launcher::cargo_fallback() {
        report.note(
            "claude-launcher",
            "fallback",
            "Claude can use the Loft executable in Cargo’s bin directory. Check its version there.",
        );
    }
    match found {
        Ok(Some(version)) => {
            let version = version.strip_prefix("loft ").and_then(safe_version);
            version_check(report, "path", &path, version);
            if codex_enabled
                && let Some(v) = version.and_then(super::Version::parse)
                && Some(v) < super::Version::parse("2.3.0-alpha.0")
            {
                let action = "The enabled Codex plugin needs Yard commands unavailable in this launcher. Update Loft on PATH.";
                report.fault("codex-launcher", "incompatible", action);
            }
        }
        Ok(None) if codex_enabled => report.fault(
            "path",
            "missing",
            "No usable loft on the hook search path. Install Loft on PATH for Codex.",
        ),
        Ok(None) => report.note(
            "path",
            "missing",
            "No usable loft on the hook search path. Check the launcher configured for your host.",
        ),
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

fn has_handler(events: &serde_json::Map<String, Value>) -> bool {
    events
        .values()
        .filter_map(Value::as_array)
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
        Some(config) if config["hooks"].as_object().is_some_and(has_handler) => "configured",
        _ if !path.exists() => "missing",
        _ => "unknown",
    };
    report.note(check, state, format!("{name} hook definitions."));
}

fn claude_settings(
    report: &mut Report,
    cwd: &Path,
    home: &Path,
    registry: Option<&Value>,
) -> Vec<Value> {
    let project = registry
        .and_then(|v| v["plugins"].as_object())
        .into_iter()
        .flatten()
        .filter(|(k, _)| loft_source(k))
        .filter_map(|(_, v)| v.as_array())
        .flatten()
        .filter_map(|entry| entry["projectPath"].as_str().map(Path::new))
        .filter(|p| cwd.starts_with(p))
        .max_by_key(|p| p.components().count())
        .or_else(|| {
            cwd.ancestors()
                .find(|dir| dir.join(".git").exists() || dir.join(".claude").is_dir())
        })
        .unwrap_or(cwd);
    let mut sources = Vec::new();
    for path in [
        home.join("settings.json"),
        project.join(".claude/settings.json"),
        project.join(".claude/settings.local.json"),
    ] {
        if let Some(value) = read(&path) {
            sources.push(value);
        } else if path.try_exists().unwrap_or(true) {
            report.unknown("claude-settings");
        }
    }
    if sources
        .iter()
        .rev()
        .find_map(|s| s["disableAllHooks"].as_bool())
        == Some(true)
    {
        report.note(
            "claude-hooks",
            "restricted",
            "disableAllHooks restricts hooks. Check Claude Code settings.",
        );
    }
    #[cfg(target_os = "macos")]
    let system = "/Library/Application Support/ClaudeCode";
    #[cfg(windows)]
    let system = r"C:\Program Files\ClaudeCode";
    #[cfg(not(any(windows, target_os = "macos")))]
    let system = "/etc/claude-code";
    managed(report, Path::new(system));
    sources
}

fn managed(report: &mut Report, root: &Path) {
    let mut paths = Vec::new();
    match fs::read_dir(root.join("managed-settings.d")) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(file)
                        if !file.file_name().to_string_lossy().starts_with('.')
                            && file.path().extension().is_some_and(|ext| ext == "json") =>
                    {
                        paths.push(file.path());
                    }
                    Err(_) => report.unknown("claude-policy"),
                    _ => {}
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => report.unknown("claude-policy"),
    }
    paths.sort();
    let mut policies = Vec::new();
    for path in std::iter::once(root.join("managed-settings.json")).chain(paths) {
        if let Some(policy) = read(&path) {
            policies.push(policy);
        } else if path.try_exists().unwrap_or(true) {
            report.unknown("claude-policy");
        }
    }
    for key in ["disableAllHooks", "allowManagedHooksOnly"] {
        if policies.iter().rev().find_map(|s| s[key].as_bool()) == Some(true) {
            report.note(
                "claude-policy",
                "restricted",
                format!("Managed files set {key}. Check the effective policy in Claude Code."),
            );
        }
    }
}

fn claude(report: &mut Report, cwd: &Path, home: &Path) {
    let registry = home.join("plugins/installed_plugins.json");
    let installed = read(&registry);
    let sources = claude_settings(report, cwd, home, installed.as_ref());
    let mut names = BTreeSet::new();
    for settings in &sources {
        if let Some(map) = settings["enabledPlugins"].as_object() {
            names.extend(map.keys().filter(|name| loft_source(name)));
        }
    }
    for name in &names {
        enabled(
            report,
            "claude-enabled",
            name,
            sources
                .iter()
                .rev()
                .find_map(|s| s["enabledPlugins"][*name].as_bool()),
        );
    }
    let Some(installed) = installed else {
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
            if !names.contains(name) {
                enabled(report, "claude-enabled", name, None);
            }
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

fn codex_plugins(report: &mut Report, home: &Path) -> (BTreeSet<PathBuf>, bool) {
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
    (roots, active_plugin && setting != Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn managed_hook_policy_includes_visible_drop_ins_in_order() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let dir = root.join("managed-settings.d");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            root.join("managed-settings.json"),
            r#"{"allowManagedHooksOnly":false}"#,
        )
        .unwrap();
        for (name, value) in [
            ("20.json", true),
            ("10.json", false),
            (".hidden.json", false),
        ] {
            fs::write(
                dir.join(name),
                format!(r#"{{"allowManagedHooksOnly":{value}}}"#),
            )
            .unwrap();
        }
        let mut report = Report::default();
        managed(&mut report, &root);
        fs::remove_dir_all(&root).unwrap();
        assert!(
            report
                .0
                .iter()
                .any(|row| row.detail.contains("allowManagedHooksOnly"))
        );
    }
}
