//! Independent checks in the presence of partial evidence.
use super::{VERSION, check, doctor, report};
use crate::common::{EPOCH, Scratch, served::free_port, yard::Yard};
use loft_ports::lock;
use serde_json::json;
use software_plant::{Clock, GitScenario};
use std::fs;

#[test]
fn the_enabled_codex_adapter_requires_a_launcher_with_codex_support() {
    let scratch = Scratch::empty();
    let codex = scratch.home().join(".codex");
    let cache = codex.join("plugins/cache/second/loft/local");
    fs::create_dir_all(cache.join("hooks")).unwrap();
    fs::write(
        cache.join("plugin.json"),
        json!({"name":"loft","version":VERSION,"hooks":"./hooks/hooks.json"}).to_string(),
    )
    .unwrap();
    fs::write(
        cache.join("hooks/hooks.json"),
        include_str!("../../../../../../plugins/codex/loft/hooks/hooks.json"),
    )
    .unwrap();
    fs::write(
        codex.join("config.toml"),
        "[features]\nhooks = true\n[plugins.\"loft@second\"]\nenabled = true\n",
    )
    .unwrap();
    for (version, fault) in [("2.2.1", true), ("2.3.0", false)] {
        let git = GitScenario::clean_on("main").launcher("loft", &format!("loft {version}"));
        let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
        command.args(["yard", "doctor", "--port", &free_port().to_string()]);
        let doc = report(command, fault);
        assert!(check(&doc, "path").to_string().contains(version));
        assert_eq!(check(&doc, "codex-definitions")["state"], "configured");
    }
}

#[test]
fn terminal_checks_include_known_codex_plugin_data() {
    let scratch = Scratch::empty();
    let codex = scratch.home().join(".codex");
    let path = codex.join("plugins/data/loft-first/test/worker.lock");
    let _worker = lock::lock(&path).unwrap();
    fs::write(
        codex.join("config.toml"),
        "[plugins.\"loft@first\"]\nenabled = true\n",
    )
    .unwrap();
    let mut command = doctor(&scratch, free_port());
    command.env_remove("PLUGIN_DATA");
    let doc = report(command, false);
    assert_eq!(check(&doc, "codex-workers")["state"], "running");
}

#[test]
fn a_worker_outside_the_fallback_directory_cannot_be_ruled_out() {
    let scratch = Scratch::empty();
    let plugin = scratch.home().join("plugin-data");
    let _worker = lock::lock(&plugin.join("worker/worker.lock")).unwrap();
    let mut inside = doctor(&scratch, free_port());
    inside.env("PLUGIN_DATA", &plugin);
    assert_eq!(
        check(&report(inside, false), "codex-workers")["state"],
        "running"
    );
    let mut outside = doctor(&scratch, free_port());
    outside.env_remove("PLUGIN_DATA");
    let doc = report(outside, false);
    let status = check(&doc, "codex-workers");
    assert!(
        status["state"] != "idle" || status.to_string().contains("PLUGIN_DATA"),
        "{status}"
    );
}

#[cfg(unix)]
#[test]
fn a_hook_error_does_not_hide_modified_loft_hooks() {
    use software_plant::codex::{CodexAppServer, Scenario};
    let scratch = Scratch::empty();
    let server = CodexAppServer::start(Scenario {
        hooks: vec![
            json!({"pluginId":"loft@test","source":"plugin","eventName":"sessionStart","enabled":true,"trustStatus":"modified","handlerType":"command"}),
        ],
        hook_warnings: vec!["PRIVATE".into()],
        ..Scenario::default()
    });
    let mut command = doctor(&scratch, free_port());
    command.arg("--app-server-socket").arg(server.path());
    let doc = report(command, true);
    assert!(doc.to_string().contains("modified"));
    assert_eq!(check(&doc, "codex-inventory")["state"], "unknown");
    assert!(!doc.to_string().contains("PRIVATE"));
}

#[cfg(unix)]
#[test]
fn an_unreadable_lock_does_not_hide_a_wildcard() {
    let scratch = Scratch::empty();
    let home = scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    std::os::unix::fs::symlink("server.lock", home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"listen":["0.0.0.0"]}).to_string(),
    )
    .unwrap();
    let doc = report(doctor(&scratch, free_port()), true);
    assert_eq!(check(&doc, "listeners")["state"], "wildcard");
}

#[test]
fn a_new_startup_is_not_a_previous_failure() {
    let yard = Yard::new();
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port();
    assert!(
        !yard
            .run(&["start", "--port", &port.to_string()])
            .status
            .success()
    );
    drop(busy);
    let home = yard.scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"pid":42}).to_string(),
    )
    .unwrap();
    let doc = report(doctor(&yard.scratch, port), false);
    assert_eq!(check(&doc, "server")["state"], "starting");
    assert!(doc.to_string().contains("bind"));
}

#[test]
fn a_resume_receipt_counts_before_the_next_start_consumes_it() {
    use sha2::{Digest as _, Sha256};
    let yard = Yard::new();
    assert!(yard.run(&["stop"]).status.success());
    let home = yard.scratch.home().join(".yard");
    let observed = fs::read(home.join("paused.json")).unwrap();
    let digest = Sha256::new()
        .chain_update(b"resume:")
        .chain_update(observed)
        .finalize();
    fs::create_dir_all(home.join("startups")).unwrap();
    fs::write(home.join(format!("startups/{digest:x}")), []).unwrap();
    let doc = report(doctor(&yard.scratch, free_port()), false);
    assert!(!doc.to_string().contains("stopped"), "{doc}");
    assert!(home.join("paused.json").exists());
}

#[test]
fn claude_enablement_is_independent_of_the_installation_registry() {
    let scratch = Scratch::empty();
    let dir = scratch.0.join(".claude");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("settings.json"),
        r#"{"enabledPlugins":{"loft@first":true}}"#,
    )
    .unwrap();
    let doc = report(doctor(&scratch, free_port()), false);
    assert_eq!(check(&doc, "claude-enabled")["state"], "enabled");
}

#[test]
fn empty_hook_events_have_no_configured_handler() {
    let scratch = Scratch::empty();
    let home = scratch.home().join(".codex/plugins/cache/first/loft/local");
    fs::create_dir_all(home.join("hooks")).unwrap();
    fs::write(
        home.join("plugin.json"),
        json!({"name":"loft","version":VERSION}).to_string(),
    )
    .unwrap();
    fs::write(
        home.join("hooks/hooks.json"),
        r#"{"hooks":{"SessionStart":[]}}"#,
    )
    .unwrap();
    let doc = report(doctor(&scratch, free_port()), false);
    assert_ne!(check(&doc, "codex-definitions")["state"], "configured");
}

#[test]
fn the_registered_port_remains_visible_beside_the_next_start_port() {
    let scratch = Scratch::empty();
    let port = free_port();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let last = listener.local_addr().unwrap().port();
    let home = scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"port":last}).to_string(),
    )
    .unwrap();
    let doc = report(doctor(&scratch, port), false);
    assert!(doc.to_string().contains(&last.to_string()), "{doc}");
}

#[test]
fn a_subdirectory_sees_claude_settings_at_the_matching_project() {
    let scratch = Scratch::empty();
    let dir = scratch.0.join(".claude");
    let sub = scratch.0.join("crates");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&sub).unwrap();
    fs::write(
        dir.join("settings.json"),
        r#"{"disableAllHooks":true,"enabledPlugins":{"loft@first":true}}"#,
    )
    .unwrap();
    let registry = scratch.home().join(".claude/plugins");
    fs::create_dir_all(&registry).unwrap();
    fs::write(registry.join("installed_plugins.json"),json!({"plugins":{"loft@first":[{"projectPath":scratch.0.canonicalize().unwrap(),"scope":"project","version":VERSION,"installPath":registry}]}}).to_string()).unwrap();
    let mut command = doctor(&scratch, free_port());
    command.current_dir(sub);
    let doc = report(command, false);
    assert_eq!(check(&doc, "claude-hooks")["state"], "restricted");
}

#[test]
fn a_user_setting_cannot_impose_a_managed_only_policy() {
    let scratch = Scratch::empty();
    let dir = scratch.home().join(".claude");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("settings.json"),
        r#"{"allowManagedHooksOnly":true}"#,
    )
    .unwrap();
    let doc = report(doctor(&scratch, free_port()), false);
    assert!(
        !doc["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["check"] == "claude-hooks" && row["state"] == "restricted"),
        "{doc}"
    );
}

#[test]
fn a_custom_claude_command_needs_no_loft_on_the_search_path() {
    let scratch = Scratch::empty();
    let git = GitScenario::clean_on("main");
    let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
    command
        .env("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND", "npx --no-install loft")
        .args(["yard", "doctor", "--port", &free_port().to_string()]);
    let doc = report(command, false);
    assert!(!doc.to_string().contains("npx"));
}

#[cfg(unix)]
#[test]
fn the_launcher_version_and_path_refer_to_the_same_relative_entry() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = Scratch::empty();
    software_plant::real_git::git(&root.0, &["init", "-q"]);
    let sub = Scratch(root.0.join("sub"));
    for (tree, v) in [(&root, "2.2.1"), (&sub, "2.3.0")] {
        fs::create_dir_all(tree.0.join("bin")).unwrap();
        let loft = tree.0.join("bin/loft");
        fs::write(&loft, format!("#!/bin/sh\necho 'loft {v}'\n")).unwrap();
        fs::set_permissions(&loft, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output = sub.loft_under_real_git_with_path_first(
        &[
            "yard",
            "doctor",
            "--port",
            &free_port().to_string(),
            "--format",
            "json",
        ],
        &["bin".into()],
    );
    let doc = crate::common::yard::document("doctor", &output);
    let path = check(&doc, "path").to_string();
    assert!(!path.contains("sub/bin/loft 2.2.1"), "{path}");
}

#[test]
fn a_not_found_response_identifies_an_unrelated_http_server() {
    use std::io::{Read as _, Write as _};
    let scratch = Scratch::empty();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let home = scratch.home().join(".yard");
    let _guard = lock::lock(&home.join("server.lock")).unwrap();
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
        peer.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\n{}")
            .unwrap();
    });
    let doc = report(doctor(&scratch, port), true);
    responder.join().unwrap();
    assert_eq!(check(&doc, "server")["state"], "occupied");
}

#[cfg(unix)]
#[test]
fn the_claude_cargo_fallback_is_visible_without_an_executable_on_path() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::empty();
    let cargo = scratch.home().join(".cargo");
    let file = cargo.join("bin/loft");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    let git = GitScenario::clean_on("main");
    let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
    command
        .env("CARGO_HOME", cargo)
        .env_remove("CLAUDE_PLUGIN_OPTION_LOFTCOMMAND")
        .args(["yard", "doctor", "--port", &free_port().to_string()]);
    let doc = report(command, false);
    assert_eq!(check(&doc, "claude-launcher")["state"], "fallback");
}
