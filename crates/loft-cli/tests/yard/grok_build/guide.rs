//! The guide's section on Grok Build: what it says of installing, trusting and removing each
//! client's plugin, and its way for a Terminal UI agent to read Yard Log at its start, run as the agent runs
//! it: the first command, whose JSON the agent reads, and the second only where the first says
//! that the tree uses Loft. Each runs in a shell that names the session, or names none.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::{Output, Stdio};

use serde_json::{Value, json};

use super::native::{Client, merged};
use super::{
    TERMINAL, TERMINAL_VERSION, WINDOW_VERSION, agent_shell, kept, open, readers, reply, shell,
    stopped, terminal,
};
use crate::common::skill::disclosure::single_spaced;
use crate::common::skill::markdown::{blocks, shell_blocks};
use crate::common::yard::{ASK, Yard, document};
use crate::common::{stderr, stdout, workspace};
use crate::yard::agents::on_request::on_request;

/// The `loft` under test.
const LOFT: &str = env!("CARGO_BIN_EXE_loft");

/// The guide's two commands, in their order: what asks whether the tree uses Loft, and the read.
pub(super) fn documented() -> [String; 2] {
    let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
    let blocks = shell_blocks(&guide).into_iter();
    let found = blocks.filter(|block| block.contains("GROK_SESSION_ID"));
    let found: Vec<String> = found.map(str::to_owned).collect();
    let [asks, reads] = <[String; 2]>::try_from(found).expect("the guide's two commands");
    assert!(asks.contains("loft yard protocol "), "{asks}");
    assert!(reads.contains("loft yard read "), "{reads}");
    [asks, reads]
}

/// Whether the agent that ran the guide's first command goes on to its second.
pub(super) fn goes_on(asked: &Output) -> bool {
    let report = serde_json::from_slice::<Value>(&asked.stdout).unwrap_or_default();
    let tree = &report["workingTree"];
    asked.status.success() && tree["usesLoft"] == json!(true) && tree.get("onRequest").is_none()
}

/// What the guide's first command gives, and its second where the agent, which reads the first
/// one's JSON, goes on to run it.
fn follow(yard: &Yard, loft: &str, session: Option<&str>) -> (Output, Option<Output>) {
    let [asks, reads] = documented();
    let asked = shell(yard, loft, &asks, session);
    let read = goes_on(&asked).then(|| shell(yard, loft, &reads, session));
    (asked, read)
}

/// The briefing `session` reads by the guide.
fn briefed(yard: &Yard, session: &str) -> String {
    let (asked, read) = follow(yard, LOFT, Some(session));
    document("protocol", &asked);
    let read = read.unwrap_or_else(|| panic!("{session}: {}", stdout(&asked)));
    assert!(read.status.success(), "{session}: {}", stderr(&read));
    let read = document("read", &read);
    read["context"]["text"].as_str().unwrap().to_owned()
}

/// A program in place of `loft` that records its arguments, prints `says` and exits with `code`;
/// and the file it records them in, which is there only once it ran.
fn stand_in(yard: &Yard, says: &str, code: u8) -> (String, PathBuf) {
    let home = yard.scratch.home();
    let (program, ran) = (home.join("loft"), home.join("ran"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nprintf '%s\\n' '{says}'\nexit {code}\n",
        ran.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program.display().to_string(), ran)
}

#[test]
fn two_terminal_ui_sessions_in_one_directory_each_read_as_the_session_their_shell_names() {
    let yard = Yard::new();
    let stage = r#"[{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]"#;
    yard.write("first", stage, &["--host", TERMINAL]);
    stopped(&yard);
    // Both sessions run by now, so neither the directory nor the latest start tells them apart.
    for session in ["first", "second"] {
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
    }
    // Each command of the one runs beside the same command of the other.
    let beside = |line: &str| {
        let both = ["first", "second"].map(|session| {
            let mut shell = agent_shell(&yard, LOFT, line, Some(session));
            shell.stdout(Stdio::piped()).stderr(Stdio::piped());
            shell.spawn().unwrap()
        });
        both.map(|shell| shell.wait_with_output().unwrap())
    };
    let [asks, reads] = documented();
    assert!(beside(&asks).iter().all(goes_on));
    let [first, second] = beside(&reads).map(|read| {
        assert!(read.status.success(), "{}", stderr(&read));
        document("read", &read)["context"]["text"].to_string()
    });
    assert!(first.contains("Your working stage: `own`"), "{first}");
    assert!(second.contains("You have no working stage."), "{second}");
    let both = json!({"grok-build-tui~first": 1, "grok-build-tui~second": 1});
    assert_eq!(readers(&yard), both);
    for (session, stage) in [("first", json!("own")), ("second", json!(null))] {
        let read = yard.read(session, &["--host", TERMINAL, "--context"]);
        assert_eq!(read["context"]["stage"]["id"], stage, "{session}");
    }
}

#[test]
fn the_guide_s_commands_name_a_session_whose_id_begins_with_a_dash() {
    for session in super::startup::DASHED {
        let yard = open();
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
        assert!(briefed(&yard, session).contains("Yard Log is open"));
        let mut own = json!({});
        own[format!("{TERMINAL}~{session}")] = json!(1);
        assert_eq!(readers(&yard), own);
    }
}

#[test]
fn an_agent_in_a_tree_turned_on_before_its_first_yard_log_reads_that_there_is_none() {
    let yard = Yard::opted_in();
    assert!(briefed(&yard, "s2").contains("no Yard Log yet"));
}

#[test]
fn in_a_tree_that_does_not_use_loft_the_agent_stops_at_the_first_command_and_leaves_nothing() {
    let yard = Yard::new();
    let machine = yard.scratch.home().join(".yard");
    let git = yard.scratch.0.join(".git");
    let before = kept(&yard);
    let (asked, read) = follow(&yard, LOFT, Some("s2"));
    assert_eq!(
        document("protocol", &asked)["workingTree"],
        json!({"usesLoft": false})
    );
    assert!(read.is_none(), "the agent read Yard Log");
    assert_eq!(kept(&yard), before);
    assert!(!machine.exists() && !git.exists());
    // The read by itself is what leaves files behind there.
    let read = shell(&yard, LOFT, &documented()[1], Some("s2"));
    assert!(read.status.success(), "{}", stderr(&read));
    assert!(machine.exists() || git.exists());
}

#[test]
fn the_agent_reads_nothing_unless_the_first_command_succeeds_and_says_true() {
    let yard = Yard::new();
    for (says, code) in [
        (r#"{"workingTree": {"usesLoft": true}}"#, 1),
        (r#"{"workingTree": {"usesLoft": false}}"#, 0),
        (r#"{"workingTree": {"usesLoft": "true"}}"#, 0),
        (r#"{"workingTree": {}}"#, 0),
        (r#"{"outcome": "error"}"#, 1),
        ("usesLoft: true", 0),
        ("", 0),
    ] {
        let (loft, ran) = stand_in(&yard, says, code);
        let (_, read) = follow(&yard, &loft, Some("s2"));
        assert!(read.is_none(), "{says} {code}");
        let asked = "yard protocol --host grok-build-tui --session=s2 --format json\n";
        assert_eq!(fs::read_to_string(&ran).unwrap(), asked, "{says} {code}");
        fs::remove_file(ran).unwrap();
    }
    let (loft, ran) = stand_in(&yard, r#"{"workingTree": {"usesLoft": true}}"#, 0);
    assert!(follow(&yard, &loft, Some("s2")).1.is_some());
    assert_eq!(
        fs::read_to_string(ran).unwrap(),
        "yard protocol --host grok-build-tui --session=s2 --format json\n\
         yard read --host grok-build-tui --session=s2 --context --mark-read --format json\n"
    );
}

#[test]
fn each_of_the_guide_s_commands_stops_before_loft_runs_where_the_shell_names_no_session() {
    let yard = Yard::new();
    let (loft, ran) = stand_in(&yard, r#"{"workingTree": {"usesLoft": true}}"#, 0);
    for line in documented() {
        for absent in [None, Some("")] {
            let output = shell(&yard, &loft, &line, absent);
            assert!(!output.status.success(), "{line} {absent:?}");
            assert_eq!(stdout(&output), "", "{line} {absent:?}");
            assert!(stderr(&output).contains("GROK_SESSION_ID"), "{line}");
            assert!(!ran.exists(), "loft ran for {absent:?}: {line}");
        }
        assert!(shell(&yard, &loft, &line, Some("s2")).status.success());
        fs::remove_file(&ran).unwrap();
    }
}

#[test]
fn an_agent_whose_shell_names_no_session_reads_as_no_one() {
    let yard = Yard::new();
    yard.write("another", ASK, &["--host", TERMINAL]);
    stopped(&yard);
    reply(&yard, &terminal(&yard, "another"));
    let before = kept(&yard);
    for absent in [None, Some("")] {
        let (asked, read) = follow(&yard, LOFT, absent);
        assert!(!asked.status.success() && read.is_none(), "{absent:?}");
        // Even an agent that goes on regardless is stopped by the second command's own check.
        let read = shell(&yard, LOFT, &documented()[1], absent);
        assert!(!read.status.success(), "{absent:?}");
    }
    // Nor does `loft` find one for a caller that names none.
    let args = ["read", "--host", TERMINAL, "--context", "--mark-read"];
    let output = yard.run(&args);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--session"), "{}", stderr(&output));
    assert_eq!(kept(&yard), before);
}

/// The guide's section on Grok Build, each run of white space one space.
fn section() -> String {
    let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
    let section = guide.split("### Grok Build\n").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    single_spaced(section)
}

/// Asserts that the guide says each of `phrases`.
fn says(phrases: &[&str]) {
    let guide = section();
    for phrase in phrases {
        assert!(guide.contains(phrase), "the guide omits: {phrase}");
    }
}

#[test]
fn the_guide_gives_each_client_s_install_path_its_trust_its_duplicates_and_its_check() {
    says(&[
        // The prerequisites.
        "Have `loft` on the search path the client gives its hooks",
        "at the version `loft --version` prints",
        // Where each client finds its plugin.
        "cp -R loft/plugins/grok-build/loft ~/.cursor/plugins/local/loft-grok-build",
        "grok plugin install ./loft/plugins/grok-build-tui/loft --trust",
        "The client passes over a link to a folder elsewhere",
        // The Agents Window's hooks, which its plugin does not bring.
        "The Agents Window can list a plugin's hooks without running them",
        "python3 loft/plugins/grok-build/user-hooks.py install",
        "~/.cursor/hooks.json",
        // Trust.
        "asks whether you trust the folder, and runs none of your plugins' hooks until you do",
        "Loft neither installs them nor answers a trust question",
        "running the command is your consent",
        // The Claude Code plugin, which both clients load, the Agents Window's file, which the
        // Terminal UI knows of, an earlier copy of the plugin and hooks set up by hand.
        "As it runs no plugin's hooks",
        "[compat.cursor] hooks = false",
        "one in an earlier copy of the plugin",
        "a file it can't read that may be Loft's",
        "**Include Third-Party Plugins, Skills, and Other Configs**",
        "grep -rls --include='*.json' --include='*.toml' 'loft yard' ~/.cursor/hooks.json",
        // Whether it works.
        "`grok inspect` lists",
        "Yard caller: --host grok-build",
    ]);
}

#[test]
fn the_guide_says_how_to_get_an_agents_window_caller_and_whose_a_failed_hook_is() {
    says(&[
        "Find `sessionStart` in the client's Execution Log first, then open a new conversation",
        "The editor's sidebar can leave it out",
        "The guards judge the agent's calls either way, unless the output says that they are unavailable",
        "A start can still reach the old conversation late",
        "open a new local conversation in the **Agents Window**",
        "The client imports Claude Code's hooks",
        "Look at where a failed hook comes from",
        "leave the other hooks on",
        "It doesn't prove who runs the command",
    ]);
}

/// The guide's TOML blocks, each line without the white space around it.
fn toml_blocks() -> Vec<String> {
    let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
    let blocks = blocks(&guide, "toml").into_iter();
    let trimmed = blocks.map(|block| block.trim().lines().map(str::trim).collect::<Vec<_>>());
    trimmed.map(|lines| lines.join("\n")).collect()
}

/// `config`, a client's `config.toml`, read as the client reads it.
fn toml(config: &str) -> Result<toml_edit::Document<String>, toml_edit::TomlError> {
    config.to_owned().parse()
}

/// The names in the list `list` of the `[plugins]` section of `config`.
fn plugins(config: &str, list: &str) -> Vec<String> {
    let config = toml(config).unwrap_or_else(|error| panic!("{config}: {error}"));
    let names = config["plugins"][list].as_array().unwrap().iter();
    names
        .map(|name| name.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_guide_adds_claude_code_s_plugin_to_the_section_an_install_left_and_keeps_what_it_held() {
    let blocks = toml_blocks();
    let disabled = blocks.iter().filter(|block| block.contains("disabled"));
    let disabled: Vec<&String> = disabled.collect();
    let [added, longer] = disabled[..] else {
        panic!("the guide's two edits: {disabled:?}");
    };
    // As `grok plugin install` leaves it, with a setting of the person's own.
    let installed =
        "[model.own]\nmodel = \"m\"\n\n[plugins]\nenabled = [\"loft-grok-build-tui\"]\n";
    let with = |line: &str| installed.replace("[plugins]\n", &format!("[plugins]\n{line}\n"));
    for (line, names) in [
        (added, vec!["loft"]),
        (longer, vec!["another-plugin", "loft"]),
    ] {
        let config = with(line);
        assert_eq!(plugins(&config, "disabled"), names);
        assert_eq!(plugins(&config, "enabled"), ["loft-grok-build-tui"]);
        assert_eq!(
            toml(&config).unwrap()["model"]["own"]["model"].as_str(),
            Some("m")
        );
    }
    // What the guide warns of.
    for config in [
        format!("{installed}\n[plugins]\n{added}\n"),
        with(&format!("{longer}\n{added}")),
    ] {
        assert!(toml(&config).is_err(), "{config}");
    }
    says(&[
        "The installation left a `[plugins]` section in that file, so edit that section and keep what it holds",
        "If it has no `disabled` list, add one line to it",
        "add `\"loft\"` after the names already there",
        "Don't add a second `[plugins]` section or a second `disabled` list",
    ]);
}

#[test]
fn the_guide_leaves_the_agents_window_s_file_out_of_the_terminal_ui_in_one_section_and_says_what_that_costs()
 {
    let blocks = toml_blocks();
    let block = blocks
        .iter()
        .find(|block| block.contains("[compat.cursor]"));
    let block = block.unwrap();
    let left_out = |config: &str| {
        let config = toml(config).unwrap_or_else(|error| panic!("{config}: {error}"));
        config["compat"]["cursor"]["hooks"].as_bool() == Some(false)
    };
    let config = "[features]\ncursor_hook_entries = true\n";
    assert!(left_out(&format!("{config}\n{block}")));
    // In a section that is there the line takes the place of its own; a second section is an error.
    let held = "[compat.cursor]\nskills = false\nhooks = true\n";
    let line = block.lines().nth(1).unwrap();
    assert!(left_out(&held.replace("hooks = true", line)));
    assert!(toml(&format!("{held}\n{block}")).is_err());
    says(&[
        "If it has no `[compat.cursor]` section, add this one",
        "If it has one, set `hooks` in it to `false` and keep what else it holds",
        "Don't add a second section or a second `hooks`",
        "every hook of that file and of a project's `.cursor/hooks.json`, not only Loft's",
    ]);
}

#[test]
fn the_guide_says_how_to_turn_off_and_remove_one_client_s_plugin_and_what_that_leaves_alone() {
    says(&[
        "grok plugin disable loft-grok-build-tui",
        "grok plugin uninstall loft-grok-build-tui --confirm",
        "rm -r ~/.cursor/plugins/local/loft-grok-build",
        "python3 loft/plugins/grok-build/user-hooks.py remove",
        "every other byte of the file stays",
        "An event whose last hook goes keeps its list, empty",
        "Neither touches the other client's plugin, Claude Code's, your other settings or any Yard Log",
        "`grok plugin update` leaves the installed copy as it was",
    ]);
}

#[test]
fn the_guide_names_the_versions_tried_the_hooks_limits_and_what_is_unverified() {
    says(&[TERMINAL_VERSION, WINDOW_VERSION]);
    says(&[
        // What a live Agents Window did, and the one thing it did not always do.
        "Three new conversations in a live window",
        "one of the three reported no caller, though the client's Execution Log showed that the hook had given it",
        "refused a `git commit` of `spec/` with other files, which left `HEAD` and the index as they were",
        "Not verified:",
        "the hooks in the editor's sidebar",
        "runs `StopFailure` where a model's answer fails",
        "delivery of `PostToolUseFailure` by a live Terminal UI",
        "Windows and Linux",
        "Cloud agents aren't supported",
        "both clients let the call go on by default",
        // Either was seen, and what the page shows of the first turn goes by it.
        "The Agents Window can send a conversation's first prompt before its start or after it",
        "Where it comes first and asks, the start brings the briefing",
        "a prompt that comes before it is neither kept nor taken for the main agent's",
        "Every other turn has both",
    ]);
}

#[test]
fn the_guide_says_where_each_client_s_counts_come_from_and_why_some_are_missing() {
    says(&[
        "Each client says what a whole turn of the main agent took, and only once it ends",
        "The `stop` hook itself",
        "`agent-host/sessions/SESSION/usage.json` in Grok's home, which is `GROK_HOME` or else `~/.grok`",
        "Neither client tells of a single request",
        "A task the agent finished earlier in the turn has none of the turn's tokens",
        "It never opens the transcript beside it",
        "Yard Client didn't serve the turn from its prompt on",
        "the first turn of a conversation in the Agents Window where its prompt comes before its start",
        "failed or was interrupted before the model's first answer",
        "Loft never adds them later",
        "which are exact to the second",
        "a change made in the very second the turn ended counts as made before it",
        "if Yard Log was opened or a merge was settled in between",
        "the turn counts in that one",
        "A turn that you interrupt counts only where the client gives its counts under the turn's own id",
        "The turn's own counts are taken then, under an unknown model",
        "The client leaves a count out",
        "or contradicts another",
        "larger than 4 MiB",
        "The tokens then count under an unknown model",
        "A subagent's tokens are never counted by themselves",
    ]);
}

#[test]
fn where_yard_client_waits_the_guide_s_agent_reads_nothing_until_the_person_asks() {
    let yard = on_request(open());
    let client = Client::Terminal;
    reply(&yard, &client.start(&yard, "s2"));
    let before = kept(&yard);
    let (asked, read) = follow(&yard, LOFT, Some("s2"));
    assert!(asked.status.success(), "{}", stderr(&asked));
    assert!(read.is_none(), "it read before the person asked");
    assert_eq!(kept(&yard), before);
    let asking = json!({ "prompt": "Use Yard" });
    reply(
        &yard,
        &merged(client.prompt(&yard, "s2", "turn-one"), &asking),
    );
    assert!(briefed(&yard, "s2").contains("Yard Log is open"));
    // Another session of the client waits on.
    assert!(follow(&yard, LOFT, Some("s3")).1.is_none());
}
