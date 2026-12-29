//! Whether Claude Code shows a session the Loft mod's Yard tools. Each MCP server named `loft` in
//! Claude Code's configuration for the working directory hides them, enabled or not, since the
//! mod's tools take that name: each is a fault. For the session `--session` names, what the Yard
//! home keeps of the mod's registration of the tools and of the session's first call of one says
//! whether the session sees them, and how to load them where Claude Code holds them back.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{Report, read};
use crate::machine::environment::directory;
use crate::yard::hosts::claude::{Seen, seen};

/// The name of the Loft mod's tools' server, which another server of that name hides.
const NAME: &str = "loft";

/// The check of the servers named [`NAME`].
const SERVERS: &str = "claude-mcp";

/// The check of the session's sight of the tools.
const SIGHT: &str = "claude-tools";

pub(super) fn inspect(report: &mut Report, cwd: &Path, session: Option<&str>) {
    let found = servers(cwd);
    if found.is_empty() {
        let none = "No MCP server named loft is configured for Claude Code here.";
        report.note(SERVERS, "clear", none);
    }
    for place in found {
        report.fault(
            SERVERS,
            "hides-tools",
            format!(
                "{place} configures an MCP server named loft, which hides the Loft mod's Yard \
                 tools whether it is enabled or not, since the mod's tools take that name. Rename \
                 the server, for example to loft-server."
            ),
        );
    }
    sight(report, session);
}

/// Each configuration of Claude Code that names a server [`NAME`] for `cwd`, by its file and
/// scope: the user's in `.claude.json`, and its projects' for each directory from `cwd` up to the
/// repository's top, each `.mcp.json` there, and the managed one. A project of `.claude.json`
/// above the repository, such as the home directory, is another project.
fn servers(cwd: &Path) -> Vec<String> {
    let cwd = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    let top = cwd.ancestors().position(|dir| dir.join(".git").exists());
    let repository: Vec<&Path> = cwd.ancestors().take(top.map_or(1, |at| at + 1)).collect();
    let mut found = Vec::new();
    let place = |file: &Path, scope: &str| format!("{} ({scope} scope)", file.display());
    if let Some(file) = directory("CLAUDE_CONFIG_DIR", "").map(|dir| dir.join(".claude.json"))
        && let Some(config) = read(&file)
    {
        if names(&config["mcpServers"]) {
            found.push(place(&file, "user"));
        }
        let projects = config["projects"].as_object().into_iter().flatten();
        let mut local = projects.filter(|(path, _)| among(&repository, Path::new(path)));
        if local.any(|(_, project)| names(&project["mcpServers"])) {
            found.push(place(&file, "local"));
        }
    }
    for dir in repository {
        let file = dir.join(".mcp.json");
        if read(&file).is_some_and(|config| names(&config["mcpServers"])) {
            found.push(place(&file, "project"));
        }
    }
    let managed = super::claude::system().join("managed-mcp.json");
    if read(&managed).is_some_and(|config| names(&config["mcpServers"])) {
        found.push(place(&managed, "managed"));
    }
    found
}

/// Whether the servers `servers` lists one named [`NAME`].
fn names(servers: &Value) -> bool {
    servers.get(NAME).is_some()
}

/// Whether the project directory `project`, as given or as it resolves, is one of `dirs`.
fn among(dirs: &[&Path], project: &Path) -> bool {
    let real = fs::canonicalize(project).ok();
    (dirs.iter()).any(|dir| *dir == project || real.as_deref() == Some(*dir))
}

/// Whether the Claude Code `session` sees Yard's tools, by what the Yard home keeps of it.
fn sight(report: &mut Report, session: Option<&str>) {
    let Some(session) = session else {
        let how = "--session <ID> names the Claude Code session whose sight of the Loft mod's \
                   Yard tools is checked.";
        report.note(SIGHT, "unchecked", how);
        return;
    };
    match seen(session) {
        Seen::Called(tool) => report.note(
            SIGHT,
            "seen",
            format!("The session called {tool}: it sees the Loft mod's Yard tools."),
        ),
        Seen::Registered(tools) => report.note(
            SIGHT,
            "registered",
            format!(
                "The Loft mod registered Yard's tools in the session, which has called none of \
                 them. Claude Code may hold the tools back until a tool search names them: \
                 search for select:{}.",
                tools.join(",")
            ),
        ),
        Seen::Unknown => report.note(
            SIGHT,
            "unknown",
            "No registration of Yard's tools is recorded for the session. The claude-plugin and \
             path checks give the plugin's and the launcher's versions: a Loft mod older than \
             this Loft records none.",
        ),
    }
}
