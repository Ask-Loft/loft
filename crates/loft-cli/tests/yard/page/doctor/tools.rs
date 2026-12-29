//! Whether a Claude Code session sees the Loft mod's Yard tools, by what the Yard home keeps of
//! the session, and each MCP server named `loft` in Claude Code's configuration, which hides them.
use std::fs;

use serde_json::{Value, json};

use super::{check, doctor, report};
use crate::common::served::free_port;
use crate::common::yard::Yard;
use crate::yard::claude::tools::{called, registered};

/// Yard's tools as the mod registers them in a session.
const TOOLS: [&str; 2] = ["mcp__loft__yard_read", "mcp__loft__yard_write"];

/// Yard Log open on an active stage by session `s1`.
fn open() -> Yard {
    let yard = Yard::new();
    let stage = r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#;
    yard.write("s1", stage, &[]);
    yard
}

/// The doctor's report in `yard`'s tree, of the session `session` where one is named.
fn doctored(yard: &Yard, session: Option<&str>, fault: bool) -> Value {
    let mut command = doctor(&yard.scratch, free_port());
    if let Some(session) = session {
        command.args(["--session", session]);
    }
    report(command, fault)
}

#[test]
fn a_session_that_called_one_of_yard_s_tools_reads_as_seeing_them() {
    let yard = open();
    registered(&yard, "s1", &TOOLS);
    called(&yard, "s1", "mcp__loft__yard_read");
    let doc = doctored(&yard, Some("s1"), false);
    let tools = check(&doc, "claude-tools");
    assert_eq!(tools["state"], "seen", "{doc}");
    assert_eq!(tools["fault"], false);
    let detail = tools["detail"].as_str().unwrap();
    assert!(detail.contains("mcp__loft__yard_read"), "{detail}");
}

#[test]
fn a_session_the_mod_registered_the_tools_in_and_that_called_none_reads_so_with_a_search_that_loads_them()
 {
    let yard = open();
    registered(&yard, "s1", &TOOLS);
    let doc = doctored(&yard, Some("s1"), false);
    let tools = check(&doc, "claude-tools");
    assert_eq!(tools["state"], "registered", "{doc}");
    assert_eq!(tools["fault"], false);
    let detail = tools["detail"].as_str().unwrap();
    assert!(detail.contains("tool search"), "{detail}");
    assert!(
        detail.contains("select:mcp__loft__yard_read,mcp__loft__yard_write"),
        "{detail}"
    );
}

#[test]
fn a_session_with_no_recorded_registration_reads_as_unknown_beside_the_plugin_and_version_checks() {
    let yard = open();
    registered(&yard, "s1", &TOOLS);
    let doc = doctored(&yard, Some("s2"), false);
    let tools = check(&doc, "claude-tools");
    assert_eq!(tools["state"], "unknown", "{doc}");
    assert_eq!(tools["fault"], false);
    let detail = tools["detail"].as_str().unwrap();
    for named in ["claude-plugin", "path"] {
        assert!(detail.contains(named), "{detail}");
        check(&doc, named);
    }
    let rows = doc["checks"].as_array().unwrap();
    let at = |name: &str| rows.iter().position(|row| row["check"] == name).unwrap();
    assert!(at("claude-tools") > at("path"), "{doc}");
}

#[test]
fn a_session_named_by_no_session_id_is_refused_without_reading_the_home() {
    let yard = open();
    let mut command = doctor(&yard.scratch, free_port());
    command.args(["--session", "../s1", "--format", "json"]);
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn without_session_the_report_gives_the_check_of_servers_named_loft_and_says_what_session_names() {
    let yard = open();
    let doc = doctored(&yard, None, false);
    assert_eq!(check(&doc, "claude-mcp")["state"], "clear", "{doc}");
    let tools = check(&doc, "claude-tools");
    assert_eq!(tools["state"], "unchecked", "{doc}");
    let detail = tools["detail"].as_str().unwrap();
    assert!(detail.contains("--session"), "{detail}");
}

#[test]
fn a_local_server_named_loft_of_a_directory_above_the_repository_is_no_fault() {
    let yard = open();
    let tree = yard.scratch.0.canonicalize().unwrap();
    let above = tree.parent().unwrap();
    let server = json!({"type": "http", "url": "https://loft.example/mcp"});
    let user = json!({"projects": {above.to_str().unwrap(): {"mcpServers": {"loft": server}}}});
    fs::write(yard.scratch.home().join(".claude.json"), user.to_string()).unwrap();
    let doc = doctored(&yard, None, false);
    assert_eq!(check(&doc, "claude-mcp")["state"], "clear", "{doc}");
}

#[test]
fn each_mcp_server_named_loft_is_a_fault_named_with_its_configuration_enabled_or_not_and_to_be_renamed()
 {
    let yard = open();
    let tree = yard.scratch.0.canonicalize().unwrap();
    let home = yard.scratch.home();
    let server = json!({"type": "http", "url": "https://loft.example/mcp"});
    let user = json!({
        "mcpServers": {"loft": server, "other": server},
        "projects": {tree.to_str().unwrap(): {
            "mcpServers": {"loft": server},
            "disabledMcpServers": ["loft"],
        }},
    });
    fs::write(home.join(".claude.json"), user.to_string()).unwrap();
    let project = json!({"mcpServers": {"loft": server}});
    fs::write(tree.join(".mcp.json"), project.to_string()).unwrap();
    let doc = doctored(&yard, None, true);
    let rows: Vec<&Value> = (doc["checks"].as_array().unwrap().iter())
        .filter(|row| row["check"] == "claude-mcp")
        .collect();
    assert_eq!(rows.len(), 3, "{doc}");
    for row in &rows {
        assert_eq!(row["state"], "hides-tools", "{row}");
        assert_eq!(row["fault"], true);
        assert!(
            row["detail"]
                .as_str()
                .unwrap()
                .contains("Rename the server"),
            "{row}"
        );
    }
    let details: Vec<&str> = rows
        .iter()
        .filter_map(|row| row["detail"].as_str())
        .collect();
    let user_file = home.join(".claude.json");
    let project_file = tree.join(".mcp.json");
    for (file, scope) in [
        (&user_file, "user"),
        (&user_file, "local"),
        (&project_file, "project"),
    ] {
        let place = format!("{} ({scope} scope)", file.display());
        assert!(
            details.iter().any(|detail| detail.contains(&place)),
            "{place} in {details:?}"
        );
    }
    assert!(!details.iter().any(|detail| detail.contains("`other`")));
}
