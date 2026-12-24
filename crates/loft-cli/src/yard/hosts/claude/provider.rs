//! What Claude Code declares as a provider of the Yard translator, and what its tools set out to
//! do in Yard's terms: the one reading of Claude Code's tool names and inputs that both of its
//! paths share, its command hooks and the Loft mod's observations.

use serde_json::Value;
use yardlog::actor::act::CLAUDE_CODE;

use crate::yard::hosts::translator::{Actor, CallIds, Files, Provider, Work};

/// Claude Code as a provider: every normalized event and counter, its own question dialogs,
/// plans and tasks answered through Yard Log.
pub static PROVIDER: Provider = Provider {
    host: CLAUDE_CODE,
    name: "Claude Code",
    session_variable: None,
    events: yardlog::session::adapter::EVENTS,
    usage: &yardlog::session::usage::COUNTERS,
    native_questions: true,
    native_plans: true,
    task_mirroring: true,
    call_ids: CallIds::MayRecur,
};

/// The tool that runs shell commands.
pub const SHELL: &str = "Bash";

/// The calls of Yard's tools a pause lets through, as the Loft mod names them: the read, and
/// `yard_assembly` with the action `resume`.
const YARD_READ: &str = "mcp__loft__yard_read";
const YARD_ASSEMBLY: &str = "mcp__loft__yard_assembly";

/// The type a subagent goes by where its hook names none, as the Loft mod names it.
const SUBAGENT: &str = "subagent";

/// The tools whose input names the one file they edit, and the field that names it.
const EDITS: [(&str, &str); 4] = [
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("Write", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// The tools that read a file or search a directory, the field that names it, and what they
/// read where the field is absent: a search runs in the agent's directory.
const READS: [(&str, &str, Option<&str>); 4] = [
    ("Read", "file_path", None),
    ("NotebookRead", "notebook_path", None),
    ("Grep", "path", Some(".")),
    ("Glob", "path", Some(".")),
];

/// The agent a Claude Code hook names: the subagent its `agent_id` names, with its type, else
/// the session's main agent. Claude Code names the subagent in every hook it runs for one.
pub fn actor(agent: Option<&str>, kind: Option<&str>) -> Actor {
    agent.map_or(Actor::Main, |id| Actor::Sub {
        id: id.to_owned(),
        kind: Some(kind.unwrap_or(SUBAGENT).to_owned()),
    })
}

/// The fields of `tool`'s input that tell what a call of it reads, edits or runs: the only ones an
/// observation of it may hold.
pub fn telling(tool: &str) -> Vec<&'static str> {
    if tool == SHELL {
        return vec!["command"];
    }
    let edits = EDITS.iter().map(|(name, field)| (*name, *field));
    let reads = READS.iter().map(|(name, field, _)| (*name, *field));
    let named = edits.chain(reads).filter(|(name, _)| *name == tool);
    let pattern = (tool == "Glob").then_some("pattern");
    named.map(|(_, field)| field).chain(pattern).collect()
}

/// What a call of `tool` with `input` sets out to do, from the real directory `dir`: the file
/// an edit names, the shell commands a `Bash` call runs, the file or directory a reading tool
/// reads, or Yard Log, which a tool of Yard's reads, or by which it resumes an Assembly.
pub fn work(tool: Option<&str>, input: &Value, dir: &str) -> Work {
    let Some(tool) = tool else {
        return Work::Other;
    };
    let text = |field: &str| input[field].as_str();
    if let Some((_, field)) = EDITS.iter().find(|(name, _)| *name == tool) {
        let paths = text(field).map(str::to_owned).into_iter().collect();
        return Work::Edit(Files {
            paths,
            from: dir.to_owned(),
        });
    }
    if tool == SHELL {
        return Work::shell(text("command"), None);
    }
    if tool == YARD_READ || (tool == YARD_ASSEMBLY && input["action"] == "resume") {
        return Work::Yard;
    }
    let Some((_, field, otherwise)) = READS.iter().find(|(name, ..)| *name == tool) else {
        return Work::Other;
    };
    let Some(mut path) = text(field).or(*otherwise).map(str::to_owned) else {
        return Work::Other;
    };
    if let Some(pattern) = text("pattern").filter(|_| tool == "Glob") {
        let head = literal_head(pattern);
        if pattern.starts_with('/') {
            path = if head.is_empty() {
                "/".to_owned()
            } else {
                head
            };
        } else if !head.is_empty() {
            path = format!("{path}/{head}");
        }
    }
    Work::Read(Files {
        paths: vec![path],
        from: dir.to_owned(),
    })
}

/// The directories a `Glob` pattern opens with, before its first wildcard.
fn literal_head(pattern: &str) -> String {
    let parts: Vec<&str> = pattern.split('/').collect();
    let wild = parts
        .iter()
        .position(|part| part.contains(['*', '?', '[', '{']));
    let end = wild.unwrap_or(parts.len().saturating_sub(1));
    parts[..end].join("/")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Work, work};

    fn read(tool: &str, input: &serde_json::Value) -> Vec<String> {
        match work(Some(tool), input, "/w/repo") {
            Work::Read(read) => read.paths,
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_reading_tool_reads_the_file_it_names_or_searches_the_agent_s_directory() {
        let file = json!({"file_path": "/w/repo/spec/a.yaml"});
        assert_eq!(read("Read", &file), ["/w/repo/spec/a.yaml"]);
        assert_eq!(read("Grep", &json!({"pattern": "x"})), ["."]);
        assert_eq!(read("Grep", &json!({"path": "spec"})), ["spec"]);
    }

    #[test]
    fn a_glob_reads_the_directories_its_pattern_opens_with() {
        let glob = |input| read("Glob", &input);
        assert_eq!(glob(json!({"pattern": "spec/**/*.yaml"})), ["./spec"]);
        assert_eq!(glob(json!({"pattern": "*.rs"})), ["."]);
        assert_eq!(glob(json!({"pattern": "/w/repo/spec/*"})), ["/w/repo/spec"]);
        assert_eq!(glob(json!({"pattern": "/*"})), ["/"]);
        assert_eq!(
            glob(json!({"path": "/w/repo", "pattern": "src/lib.rs"})),
            ["/w/repo/src"]
        );
    }

    #[test]
    fn an_edit_names_its_one_file_and_a_shell_call_its_commands() {
        let edit = work(
            Some("NotebookEdit"),
            &json!({"notebook_path": "n.ipynb"}),
            "/w",
        );
        assert!(matches!(edit, Work::Edit(edit) if edit.paths == ["n.ipynb"]));
        let shell = work(Some("Bash"), &json!({"command": "ls; cat a"}), "/w");
        assert!(matches!(shell, Work::Shell { commands, .. } if commands.len() == 2));
        assert!(matches!(
            work(Some("WebFetch"), &json!({}), "/w"),
            Work::Other
        ));
        assert!(matches!(work(None, &json!({}), "/w"), Work::Other));
    }
}
