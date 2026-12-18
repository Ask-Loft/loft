//! Cases where the active adapter differs from a saved setting.
use super::{VERSION, check, doctor, report};
use crate::common::{EPOCH, Scratch, served::free_port};
use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};
use std::fs;

fn launcher(scratch: &Scratch, version: Option<&str>, fault: bool) -> Value {
    let mut git = GitScenario::clean_on("main");
    if let Some(v) = version {
        git = git.launcher("loft", &format!("loft {v}"));
    }
    let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
    command
        .env_remove("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND")
        .env("CARGO_HOME", scratch.home().join(".cargo"))
        .args(["yard", "doctor", "--port", &free_port().to_string()]);
    report(command, fault)
}

fn claude(scratch: &Scratch) {
    let dir = scratch.home().join(".claude");
    let installed = dir.join("plugins/loft");
    fs::create_dir_all(installed.join("hooks")).unwrap();
    fs::write(
        installed.join("hooks/hooks.json"),
        include_str!("../../../../../../plugins/claude/loft/hooks/hooks.json"),
    )
    .unwrap();
    fs::write(dir.join("plugins/installed_plugins.json"),json!({"plugins":{"loft@first":[{"projectPath":scratch.0.canonicalize().unwrap(),"scope":"project","version":VERSION,"installPath":installed}]}}).to_string()).unwrap();
    fs::write(
        dir.join("settings.json"),
        r#"{"enabledPlugins":{"loft@first":true}}"#,
    )
    .unwrap();
}

#[test]
fn disabling_plugins_overrides_a_retained_enabled_entry() {
    let scratch = Scratch::empty();
    let codex = scratch.home().join(".codex");
    fs::create_dir_all(&codex).unwrap();
    fs::write(
        codex.join("config.toml"),
        "[features]\nplugins=false\nhooks=true\n[plugins.\"loft@first\"]\nenabled=true\n",
    )
    .unwrap();
    launcher(&scratch, Some("2.2.1"), false);
}

#[test]
fn an_enabled_default_claude_install_needs_a_yard_launcher() {
    let scratch = Scratch::empty();
    claude(&scratch);
    launcher(&scratch, None, true);
    launcher(&scratch, Some("2.2.1"), true);
}

#[test]
fn a_saved_claude_launcher_is_detected_without_disclosing_or_running_it() {
    let scratch = Scratch::empty();
    claude(&scratch);
    let dir = scratch.0.join(".claude");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("settings.json"),
        r#"{"pluginConfigs":{"loft@first":{"options":{"loftCommand":"PRIVATE"}}}}"#,
    )
    .unwrap();
    let doc = launcher(&scratch, None, false);
    assert_eq!(check(&doc, "claude-launcher")["state"], "custom");
    assert!(!doc.to_string().contains("PRIVATE"));
}

#[test]
fn the_nested_project_supplies_its_own_hook_restrictions() {
    let scratch = Scratch::empty();
    claude(&scratch);
    let sub = scratch.0.join("nested");
    fs::create_dir_all(sub.join(".git")).unwrap();
    fs::create_dir_all(sub.join(".claude")).unwrap();
    fs::write(
        sub.join(".claude/settings.local.json"),
        r#"{"disableAllHooks":true}"#,
    )
    .unwrap();
    let mut command = doctor(&scratch, free_port());
    command.current_dir(sub);
    let doc = report(command, false);
    assert_eq!(check(&doc, "claude-hooks")["state"], "restricted");
}

#[cfg(unix)]
#[test]
fn a_broken_path_launcher_does_not_allow_the_cargo_fallback() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::empty();
    let bin = scratch.0.join("bin");
    for dir in [&bin, &scratch.home().join(".cargo/bin")] {
        fs::create_dir_all(dir).unwrap();
        let file = dir.join("loft");
        fs::write(&file, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut command = scratch.command(Some(&GitScenario::clean_on("main")), &Clock::fixed(EPOCH));
    let path = command
        .get_envs()
        .find(|(k, _)| *k == "PATH")
        .unwrap()
        .1
        .unwrap();
    let paths =
        std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(path)))
            .unwrap();
    command
        .env("PATH", paths)
        .env("CARGO_HOME", scratch.home().join(".cargo"))
        .env_remove("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND")
        .args(["yard", "doctor", "--port", &free_port().to_string()]);
    let doc = report(command, false);
    assert!(!doc.to_string().contains("fallback"));
    assert!(
        check(&doc, "path")
            .to_string()
            .contains(bin.to_str().unwrap())
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_receipt_does_not_confirm_a_pause() {
    let scratch = Scratch::empty();
    let dir = scratch.home().join(".yard");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("paused.json"), "{}").unwrap();
    std::os::unix::fs::symlink("startups", dir.join("startups")).unwrap();
    let doc = report(doctor(&scratch, free_port()), false);
    assert_eq!(check(&doc, "pause")["state"], "unknown");
}

#[cfg(unix)]
#[test]
fn an_unreadable_worker_lock_does_not_hide_its_active_sibling() {
    let scratch = Scratch::empty();
    let dir = scratch.home().join(".yard/codex");
    let _worker = loft_ports::lock::lock(&dir.join("one/worker.lock")).unwrap();
    fs::create_dir_all(dir.join("two")).unwrap();
    std::os::unix::fs::symlink("worker.lock", dir.join("two/worker.lock")).unwrap();
    let doc = report(doctor(&scratch, free_port()), false);
    assert_eq!(check(&doc, "codex-workers")["state"], "running");
    assert_eq!(check(&doc, "worker-locations")["state"], "unknown");
}

#[test]
fn codex_needs_a_supported_manifest_and_a_known_hook_event() {
    let scratch = Scratch::empty();
    let install = scratch.home().join(".codex/plugins/cache/first/loft/local");
    fs::create_dir_all(install.join("hooks")).unwrap();
    for (schema, event) in [
        (true, "SessionStart"),
        (false, "SessionStrat"),
        (false, "PostModelRequest"),
    ] {
        let mut manifest = json!({"name":"loft","version":VERSION,"hooks":"./hooks/hooks.json"});
        if schema {
            manifest["$schema"] = json!("https://example.com/schema");
        }
        fs::write(install.join("plugin.json"), manifest.to_string()).unwrap();
        fs::write(install.join("hooks/hooks.json"),json!({"hooks":{(event):[{"hooks":[{"type":"command","command":"loft yard codex hook"}]}]}}).to_string()).unwrap();
        let doc = report(doctor(&scratch, free_port()), false);
        assert_eq!(
            check(&doc, "codex-definitions")["state"] == "configured",
            event == "PostModelRequest"
        );
    }
}

#[test]
fn a_stopping_server_is_not_an_unrelated_service() {
    use std::io::{Read as _, Write as _};
    let scratch = Scratch::empty();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let home = scratch.home().join(".yard");
    let _guard = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"instance":"private-id","port":port}).to_string(),
    )
    .unwrap();
    fs::write(home.join("token"), "private-token").unwrap();
    let responder = std::thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        let mut bytes = [0; 1024];
        let n = peer.read(&mut bytes).unwrap();
        assert!(!String::from_utf8_lossy(&bytes[..n]).contains("private"));
        let body = r#"{"errors":[{"kind":"stopping","message":"the page server is stopping","sites":[]}]}"#;
        peer.write_all(
            format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .unwrap();
    });
    let doc = report(doctor(&scratch, port), false);
    responder.join().unwrap();
    assert_ne!(check(&doc, "server")["state"], "occupied");
}
