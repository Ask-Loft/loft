//! What a native object of each client is read as, which the Terminal UI's empty reply cannot
//! show: the client, and the caller and directory its start names.

use std::env;

use serde_json::{Value, json};

use super::hook::{Client, start};

/// The client, host, session and directory `hook` names, or none where it asks for nothing.
fn read(hook: &Value) -> Option<(Client, &'static str, String, String)> {
    let start = start(hook.as_object().unwrap()).unwrap()?;
    let scene = start.scene;
    let (session, dir) = (scene.session().to_owned(), scene.dir().to_owned());
    Some((start.client, scene.provider.host, session, dir))
}

fn terminal(root: &str, cwd: &str) -> Value {
    json!({
        "hookEventName": "session_start", "sessionId": "abc", "cwd": cwd, "workspaceRoot": root,
        "timestamp": 123, "permissionMode": "default", "source": "startup",
        "hook_event_name": "SessionStart", "session_id": "abc", "permission_mode": "default",
    })
}

#[test]
fn a_terminal_ui_start_names_its_session_and_directory_under_the_terminal_ui_s_own_host() {
    let root = env::temp_dir().canonicalize().unwrap();
    let below = root.join(format!("grok-build-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&below).unwrap();
    let [root, below] = [root, below].map(|dir| dir.display().to_string());
    let mut hook = terminal(&root, &below);
    hook["host"] = json!("claude-code");
    let named = (
        Client::Terminal,
        "grok-build-tui",
        "abc".to_owned(),
        below.clone(),
    );
    assert_eq!(read(&hook), Some(named.clone()));
    for alias in ["hook_event_name", "session_id"] {
        hook.as_object_mut().unwrap().remove(alias);
        assert_eq!(read(&hook), Some(named.clone()), "without {alias}");
    }
    std::fs::remove_dir(below).unwrap();
}

#[test]
fn an_agents_window_start_names_its_conversation_under_the_agents_window_s_host() {
    let root = env::temp_dir()
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    let hook = json!({"hook_event_name": "sessionStart", "conversation_id": "abc",
        "workspace_roots": [root], "is_background_agent": false, "host": "grok-build-tui"});
    let named = (Client::AgentsWindow, "grok-build", "abc".to_owned(), root);
    assert_eq!(read(&hook), Some(named));
}

#[test]
fn the_terminal_ui_s_alias_alone_is_an_event_the_agents_window_does_not_serve() {
    let root = env::temp_dir()
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    let hook = json!({"hook_event_name": "SessionStart", "session_id": "abc",
        "cwd": root, "source": "startup"});
    assert_eq!(read(&hook), None);
}
