//! What a native object of each client is read as, which the client's reply cannot show: the
//! client, and the caller and directory its start names.

use std::env;

use serde_json::{Value, json};

use super::hook::{self, Client};
#[cfg(unix)]
use super::place::{LINKS, reached};
#[cfg(unix)]
use crate::yard::session::uses_loft;

/// The client, host, session and directory `hook` names, or none where it asks for nothing.
fn read(hook: &Value) -> Option<(Client, &'static str, String, String)> {
    let hook = hook::read(hook.as_object().unwrap()).unwrap()?;
    let dir = hook.place.at().unwrap().dir.display().to_string();
    let host = hook.client.provider().host;
    Some((hook.client, host, hook.session.to_owned(), dir))
}

fn terminal(root: &str, cwd: &str) -> Value {
    json!({
        "hookEventName": "session_start", "sessionId": "abc", "cwd": cwd, "workspaceRoot": root,
        "timestamp": "2026-01-01T00:00:00.000000+00:00", "permissionMode": "default", "source": "new",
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

#[cfg(unix)]
#[test]
fn a_start_through_a_link_keeps_the_directory_the_link_led_to_when_it_was_read() {
    use std::fs;
    use std::os::unix::fs::symlink;
    let scratch = env::temp_dir().join(format!("grok-build-{}", uuid::Uuid::new_v4()));
    // The one uses Loft and the other does not.
    for dir in ["one/.git", "other/.git"] {
        fs::create_dir_all(scratch.join(dir)).unwrap();
    }
    fs::write(scratch.join("one/loft.lock.json"), "{}").unwrap();
    let scratch = scratch.canonicalize().unwrap();
    let link = scratch.join("link");
    let shown = |path: &std::path::Path| path.display().to_string();
    let window = json!({"hook_event_name": "sessionStart", "conversation_id": "abc",
        "workspace_roots": [link], "is_background_agent": false});
    for hook in [window, terminal(&shown(&link), &shown(&link))] {
        symlink(scratch.join("one"), &link).unwrap();
        let read = read(&hook).unwrap();
        fs::remove_file(&link).unwrap();
        symlink(scratch.join("other"), &link).unwrap();
        // What the briefing is read in and what is asked of Loft are the one directory.
        assert_eq!(read.3, shown(&scratch.join("one")));
        let agent = yardlog::Agent::main_in(read.1, &read.2);
        let acts = uses_loft::of(std::path::Path::new(&read.3), Some(&agent));
        assert!(matches!(acts, uses_loft::Acts::On(_)), "{acts:?}");
        fs::remove_file(&link).unwrap();
    }
    fs::remove_dir_all(scratch).unwrap();
}

#[cfg(unix)]
#[test]
fn a_directory_that_is_gone_is_told_by_where_the_links_left_led() {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    let scratch = env::temp_dir().join(format!("grok-gone-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(scratch.join("kept")).unwrap();
    let scratch = scratch.canonicalize().unwrap();
    for (link, to) in [
        ("absolute", &*scratch.join("gone/below")),
        ("relative", Path::new("kept/../gone")),
        ("round", Path::new("round")),
    ] {
        symlink(to, scratch.join(link)).unwrap();
    }
    let led = |path: &str| reached(&scratch.join(path), LINKS);
    assert_eq!(led("kept/x/y"), Some(scratch.join("kept/x/y")));
    assert_eq!(led("absolute/x"), Some(scratch.join("gone/below/x")));
    assert_eq!(led("relative/x"), Some(scratch.join("gone/x")));
    assert_eq!(led("kept/../kept/x"), Some(scratch.join("kept/x")));
    assert_eq!(led("gone/../kept"), None, "up out of what is gone");
    assert_eq!(led("round/x"), None, "a link to itself");
    fs::remove_dir_all(scratch).unwrap();
}
