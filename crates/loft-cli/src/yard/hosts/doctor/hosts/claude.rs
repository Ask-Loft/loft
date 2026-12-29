//! Observe local Claude settings separately from the installation registry.
use super::{Report, definition, enabled, loft_source, read, safe_version, version_check};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn claude_settings(
    report: &mut Report,
    cwd: &Path,
    home: &Path,
    registry: Option<&Value>,
) -> Vec<Value> {
    let registered = registry
        .and_then(|v| v["plugins"].as_object())
        .into_iter()
        .flatten()
        .filter(|(k, _)| loft_source(k))
        .filter_map(|(_, v)| v.as_array())
        .flatten()
        .filter_map(|entry| entry["projectPath"].as_str().map(Path::new))
        .filter(|p| cwd.starts_with(p))
        .max_by_key(|p| p.components().count());
    let project = cwd
        .ancestors()
        .find(|dir| Some(*dir) == registered || dir.join(".git").exists())
        .or_else(|| {
            cwd.ancestors()
                .find(|dir| dir.join(".claude") != home && dir.join(".claude").is_dir())
        });
    let mut sources = Vec::new();
    let mut paths = vec![home.join("settings.json")];
    if let Some(root) = project
        && root.join(".claude") != home
    {
        paths.extend([
            root.join(".claude/settings.json"),
            root.join(".claude/settings.local.json"),
        ]);
    }
    for path in paths {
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
    managed(report, system());
    sources
}

/// The directory of the files by which an organization manages Claude Code on this machine.
pub(super) fn system() -> &'static Path {
    #[cfg(target_os = "macos")]
    let system = "/Library/Application Support/ClaudeCode";
    #[cfg(windows)]
    let system = r"C:\Program Files\ClaudeCode";
    #[cfg(not(any(windows, target_os = "macos")))]
    let system = "/etc/claude-code";
    Path::new(system)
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

#[derive(Default)]
pub(super) struct Launch {
    pub(super) custom: bool,
    pub(super) default_enabled: bool,
}

fn commands(report: &mut Report, sources: &[Value]) -> Launch {
    let mut names = BTreeSet::new();
    for settings in sources {
        for key in ["enabledPlugins", "pluginConfigs"] {
            if let Some(map) = settings[key].as_object() {
                names.extend(map.keys().filter(|name| loft_source(name)));
            }
        }
    }
    let override_command = std::env::var_os("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND")
        .map(|s| !matches!(s.to_string_lossy().trim(), "" | "loft"));
    let disabled = sources
        .iter()
        .rev()
        .find_map(|s| s["disableAllHooks"].as_bool())
        == Some(true);
    let mut launch = Launch {
        custom: override_command == Some(true),
        default_enabled: false,
    };
    for name in names {
        let active = sources
            .iter()
            .rev()
            .find_map(|s| s["enabledPlugins"][name].as_bool());
        enabled(report, "claude-enabled", name, active);
        let custom = override_command.unwrap_or_else(|| {
            sources
                .iter()
                .rev()
                .find_map(|s| s["pluginConfigs"][name]["options"]["loftCommand"].as_str())
                .is_some_and(|s| !matches!(s.trim(), "" | "loft"))
        });
        launch.custom |= custom && active != Some(false);
        launch.default_enabled |= !custom && active == Some(true) && !disabled;
    }
    launch
}

pub(super) fn inspect(report: &mut Report, cwd: &Path, home: &Path) -> Launch {
    let registry = home.join("plugins/installed_plugins.json");
    let installed = read(&registry);
    let sources = claude_settings(report, cwd, home, installed.as_ref());
    let launch = commands(report, &sources);
    let Some(installed) = installed else {
        report.unknown("claude-plugin");
        return launch;
    };
    let Some(plugins) = installed["plugins"].as_object() else {
        report.unknown("claude-plugin");
        return launch;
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
            if !sources.iter().any(|s| {
                s["enabledPlugins"].get(name).is_some() || s["pluginConfigs"].get(name).is_some()
            }) {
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
    launch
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
