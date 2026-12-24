//! Treat the app server's inventory as evidence, never authority to alter trust.
use super::super::codex::app_server::Connection;
use super::{Report, hosts::loft_source};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
struct Counts {
    enabled: usize,
    disabled: usize,
    trusted: usize,
    managed: usize,
    untrusted: usize,
    modified: usize,
    unknown: usize,
    review: bool,
    missing_enablement: bool,
}

impl Counts {
    fn observe(&mut self, hook: &Value) {
        let Some(enabled) = hook["enabled"].as_bool() else {
            self.missing_enablement = true;
            self.unknown += 1;
            return;
        };
        if enabled {
            self.enabled += 1;
        } else {
            self.disabled += 1;
        }
        match hook["trustStatus"].as_str() {
            Some("trusted") => self.trusted += 1,
            Some("managed") => self.managed += 1,
            Some("untrusted") => {
                self.untrusted += 1;
                self.review |= enabled;
            }
            Some("modified") => {
                self.modified += 1;
                self.review |= enabled;
            }
            _ => self.unknown += 1,
        }
    }

    fn emit(&self, report: &mut Report, source: &str) {
        let detail = format!(
            "{source} · {} enabled, {} disabled. {} managed, {} trusted, {} untrusted, {} modified, {} unknown.",
            self.enabled,
            self.disabled,
            self.managed,
            self.trusted,
            self.untrusted,
            self.modified,
            self.unknown
        );
        if self.review {
            let action = format!("Inspect the enabled hooks from {source} in Codex /hooks.");
            report.fault(
                "codex-hooks",
                "review",
                format!("{detail} {action} Trust only intended changes and start a new session."),
            );
        } else if self.enabled == 0 && self.disabled > 0 && !self.missing_enablement {
            report.note("codex-hooks", "disabled", detail);
        } else if self.unknown > 0 {
            report.note(
                "codex-hooks",
                "unknown",
                format!("{detail} Inspect /hooks in Codex."),
            );
        } else {
            report.note("codex-hooks", "enabled", detail);
        }
    }
}

pub(super) fn inspect(report: &mut Report, root: &Path, path: Option<&Path>) {
    let inventory = path.and_then(|path| Connection::hooks(path, root).ok());
    let Some((hooks, complete)) = inventory.as_ref().and_then(|v| for_directory(v, root)) else {
        report.note(
            "codex-hooks",
            "unknown",
            "No usable Codex hook inventory. Inspect /hooks in Codex.",
        );
        return;
    };
    let mut groups = BTreeMap::<&str, Counts>::new();
    for hook in hooks {
        if hook["source"] == "plugin"
            && let Some(source) = hook["pluginId"].as_str().filter(|s| loft_source(s))
        {
            groups.entry(source).or_default().observe(hook);
        }
    }
    if !complete {
        report.note(
            "codex-inventory",
            "unknown",
            "Codex returned a partial hook list. Inspect /hooks for missing entries.",
        );
    }
    if groups.is_empty() && !complete {
        report.unknown("codex-hooks");
    } else if groups.is_empty() {
        report.note(
            "codex-hooks",
            "missing",
            "Codex listed no Loft hooks for this directory.",
        );
    }
    for (name, counts) in groups {
        counts.emit(report, name);
    }
}

fn for_directory<'a>(value: &'a Value, root: &Path) -> Option<(&'a [Value], bool)> {
    let row = value["data"].as_array()?.iter().find(|row| {
        row["cwd"]
            .as_str()
            .is_some_and(|cwd| Path::new(cwd) == root)
    })?;
    let complete = ["warnings", "errors"]
        .iter()
        .all(|key| row[*key].as_array().is_some_and(Vec::is_empty));
    Some((row["hooks"].as_array()?, complete))
}
