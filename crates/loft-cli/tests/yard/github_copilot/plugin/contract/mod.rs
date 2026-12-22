//! The committed plugin in the real local Copilot clients, run on demand against the `loft` under test:
//! the Copilot CLI, and the Copilot runtime that Visual Studio Code bundles, driven through the SDK
//! beside it. Visual Studio Code itself isn't started. Each session has a home of its own, a model on
//! the loopback interface and no account. Run them with
//!
//! ```sh
//! LOFT_COPILOT_CONTRACT_BINARY=/path/to/copilot \
//!   LOFT_COPILOT_CONTRACT_APP="/Applications/Visual Studio Code.app" \
//!   cargo nextest run -p loft-cli --run-ignored only \
//!   -E 'test(/yard::github_copilot::plugin::contract::/)'
//! ```
//!
//! A client's list of skills, a hook that ran and answered, and what reached the model are held apart,
//! each in a session of its own: none is proof of another.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::{Value, json};
use software_plant::real_git;

use super::super::{HOST, context_of, native};
use super::{CLI_VERSION, CODE_VERSION, REMOVE, RUNTIME_VERSION, TURN_OFF};
use crate::common::repo::Repo;
use crate::common::skill::disclosure::read;
use crate::common::snapshot::snapshot;
use crate::common::yard::ASK;
use crate::common::yard::claude::claude_plugin;
use crate::common::yard::github_copilot::{HOOK, PLUGIN};
use crate::common::yard::grok_build::python;
use crate::common::{stderr, stdout, workspace};
use crate::yard::grok_build::COMMIT;

const BRANCH: &str = "feat/copilot-contract";

/// What the agent runs after the refused commit: the session its shell is in, as Copilot names it.
const NAMES_ITSELF: &str = "echo \"in=$COPILOT_AGENT_SESSION_ID\"";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Client {
    /// The Copilot CLI.
    Cli,
    /// The Copilot runtime bundled with Visual Studio Code.
    Code,
}

/// What one session of a client showed, in the repository it ran in.
struct Session {
    repo: Repo,
    seen: Value,
    /// How many commits the repository had before it.
    before: String,
}

/// How many commits the branch checked out in `repo` has.
fn commits(repo: &Repo) -> String {
    stdout(&repo.git_ok(&["rev-list", "--count", "HEAD"]))
}

/// A repository that uses Loft, with Yard Log open at its first revision, whose next commit holds
/// `spec/` and code, which the guards refuse. Its person stopped the page server, so that no session
/// leaves one running.
fn project() -> Repo {
    let repo = Repo::new();
    repo.git_ok(&["checkout", "--quiet", "-b", BRANCH]);
    repo.git_ok(&["config", "loft.guards", "enforce"]);
    let batch = repo.0.home().join("batch.json");
    fs::write(&batch, ASK).unwrap();
    let batch = batch.display().to_string();
    let write = ["yard", "write", "--session", "owner", "--input", &batch];
    for args in [&write[..], &["yard", "stop"]] {
        let output = repo.0.loft_under_real_git(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    }
    for path in ["spec/contract.yaml", "src/contract.rs"] {
        let file = repo.0.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
        repo.git_ok(&["add", path]);
    }
    repo
}

/// Where a person of `repo` keeps the checkout the plugin is installed from.
fn checkout(repo: &Repo) -> PathBuf {
    repo.0.home().canonicalize().unwrap().join("checkout")
}

/// The setting `name`, which names a real client.
fn named(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("name the client in {name}"))
}

impl Client {
    /// A session with the plugin installed, in which the agent tries the refused commit and then
    /// says which session its shell is in.
    fn session(self) -> Session {
        self.session_after("", None, project())
    }

    /// Such a session in `repo` once the CLI ran the plugin commands `then`, with `shared` for the
    /// settings the project shares with Claude Code, where there are any.
    fn session_after(self, then: &str, shared: Option<&Value>, repo: Repo) -> Session {
        let before = commits(&repo);
        let then = then
            .lines()
            .map(|line| line.strip_prefix("copilot plugin ").unwrap());
        let mut plan = json!({
            "loft": env!("CARGO_BIN_EXE_loft"), "work": repo.0.0, "home": repo.0.home(),
            "binary": named("LOFT_COPILOT_CONTRACT_BINARY"), "then": then.collect::<Vec<_>>(), "shared": shared,
            "commands": [COMMIT, NAMES_ITSELF], "checkout": checkout(&repo),
        });
        if self == Self::Code {
            plan["application"] = json!(named("LOFT_COPILOT_CONTRACT_APP"));
        }
        let mut command = python(&repo.0.home());
        real_git::isolate(&mut command);
        let script = "crates/loft-cli/tests/yard/github_copilot/plugin/contract/session.py";
        let mut running = command
            .arg(workspace().join(script))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = running.stdin.take().unwrap();
        input.write_all(plan.to_string().as_bytes()).unwrap();
        drop(input);
        let output = running.wait_with_output().unwrap();
        assert!(output.status.success(), "{self:?}: {}", stderr(&output));
        let seen: Value = serde_json::from_slice(&output.stdout).unwrap();
        self.check_versions(&seen["versions"]);
        Session { repo, seen, before }
    }

    /// That the clients are those the guide names; a newer one calls for a review of both.
    fn check_versions(self, versions: &Value) {
        let cli = versions["cli"].as_str().unwrap();
        let mut words = cli.split(|c: char| !(c.is_ascii_alphanumeric() || ".-".contains(c)));
        assert!(
            words.any(|word| word.trim_end_matches('.') == CLI_VERSION),
            "{cli}"
        );
        if self == Self::Code {
            assert_eq!(versions["code"], CODE_VERSION);
            assert_eq!(versions["runtime"], RUNTIME_VERSION);
        }
    }
}

/// The text of `message`, whether the client sent it whole or in parts.
fn text(message: &Value) -> String {
    let content = &message["content"];
    let parts = content.as_array().into_iter().flatten();
    let parts = parts.filter_map(|part| part["text"].as_str());
    content
        .as_str()
        .map_or_else(|| parts.collect(), str::to_owned)
}

/// What lies in `text` between `open` and the `close` after it.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    Some(text.split_once(open)?.1.split_once(close)?.0)
}

impl Session {
    /// The text of each message of each request the model was sent in the conversation.
    fn requests(&self) -> Vec<Vec<String>> {
        let requests = self.seen["requests"].as_array().unwrap();
        assert!(!requests.is_empty(), "the client asked the model nothing");
        let texts = |request: &Value| request.as_array().unwrap().iter().map(text).collect();
        requests.iter().map(texts).collect()
    }

    /// The result of each command the agent ran, as the model was told it.
    fn results(&self) -> Vec<String> {
        let last = self.seen["requests"].as_array().unwrap().last().unwrap();
        let messages = last.as_array().unwrap().iter();
        let results = messages.filter(|message| message["role"] == "tool");
        results.map(text).collect()
    }

    /// The skills the first request lists under `name`, each by its description and its source.
    fn skills(&self, name: &str) -> Vec<(String, String)> {
        let first = self.requests()[0].join("\n");
        let listed = first.split("<skill>").skip(1);
        let listed = listed.filter(|skill| between(skill, "<name>", "</name>") == Some(name));
        listed
            .map(|skill| {
                let field = |field: &str| {
                    let value = between(skill, &format!("<{field}>"), &format!("</{field}>"));
                    value.unwrap_or_else(|| panic!("no {field}: {skill}"))
                };
                let described = ["&apos;", "&#39;", "&#x27;"]
                    .iter()
                    .fold(field("description").to_owned(), |text, entity| {
                        text.replace(entity, "'")
                    });
                (described, field("location").to_owned())
            })
            .collect()
    }

    /// Each run of a hook of Loft's, whatever plugin or file registered it.
    fn hooks(&self) -> &[Value] {
        self.seen["hooks"].as_array().unwrap()
    }

    /// The one run of the plugin's hook for `event`, of the call of `command` where it is a call's.
    fn hook_of(&self, event: &str, command: Option<&str>) -> &Value {
        let runs = self.hooks().iter().filter(|run| {
            let hook = &run["hook"];
            let called = command.is_none_or(|command| hook["tool_input"]["command"] == command);
            hook["hook_event_name"] == event && called
        });
        let [run] = runs.collect::<Vec<_>>()[..] else {
            panic!("not one {event}: {:?}", self.hooks());
        };
        run
    }

    fn hook(&self, event: &str) -> &Value {
        self.hook_of(event, None)
    }

    /// That each event reached the plugin's hook once, and no other hook of Loft's.
    fn check_each_event_is_told_of_once(&self) {
        for event in ["SessionStart", "UserPromptSubmit", "Stop", "SessionEnd"] {
            self.hook(event);
        }
        for command in [COMMIT, NAMES_ITSELF] {
            self.hook_of("PreToolUse", Some(command));
        }
        self.hook_of("PostToolUse", Some(NAMES_ITSELF));
        let told = self.hooks().iter().map(|run| {
            let hook = &run["hook"];
            format!("{}{}", hook["hook_event_name"], hook["tool_use_id"])
        });
        let own = HOOK.strip_prefix("loft ").unwrap();
        let commands = self.hooks().iter().all(|run| run["command"] == own);
        assert!(commands, "another hook of Loft's ran: {:?}", self.hooks());
        assert_eq!(told.collect::<BTreeSet<_>>().len(), self.hooks().len());
    }

    /// That the model's context holds one briefing: the one the start's hook gave, for its session.
    fn check_the_model_was_briefed_once(&self) {
        let start = self.hook("SessionStart");
        let session = start["hook"]["session_id"].as_str().unwrap();
        let given = &context_of(&start["reply"]);
        let caller = format!("Yard caller: --host {HOST} --session={session}.");
        for request in self.requests() {
            let request = request.join("\n");
            assert_eq!(request.matches("Yard caller: --host").count(), 1);
            assert_eq!(request.matches(given).count(), 1, "{request}");
        }
        for said in [
            &caller,
            &format!("Yard Log of `{BRANCH}`"),
            "Yard Log is open, at revision 1.",
        ] {
            assert!(given.contains(said), "{given} lacks {said}");
        }
    }
}

fn lists_both_skills_in_the_model_s_input(client: Client) {
    let session = client.session();
    for name in ["loft-spec", "yard"] {
        let skill = read(&format!("{PLUGIN}/skills/{name}/SKILL.md"));
        let described = skill
            .lines()
            .find_map(|line| line.strip_prefix("description: "));
        // A client may cut a long description short.
        let opening: String = described.unwrap().chars().take(60).collect();
        let listed = session.skills(name);
        let [(description, location)] = &listed[..] else {
            panic!("{name}: {listed:?}");
        };
        assert!(description.starts_with(&opening), "{name}: {description}");
        assert_eq!(location, "plugin", "{name}");
    }
}

fn runs_the_start_hook_with_a_successful_reply(client: Client) {
    let session = client.session();
    let start = session.hook("SessionStart");
    assert_eq!(start["status"], 0, "{start}");
    assert_eq!(start["error"], "", "{start}");
    context_of(&start["reply"]);
    session.check_each_event_is_told_of_once();
}

fn gives_the_model_one_briefing(client: Client) {
    let session = client.session();
    session.check_the_model_was_briefed_once();
    // The caller it names is the session Copilot names to the agent's shell.
    let id = session.hook("SessionStart")["hook"]["session_id"].clone();
    let id = id.as_str().unwrap();
    let named = session.results().pop().unwrap();
    assert!(named.contains(&format!("in={id}")), "{named}");
    // The read the briefing stands for is that caller's own.
    let read = fs::read(session.repo.0.home().join(".yard/last-read.json")).unwrap();
    let read: Value = serde_json::from_slice(&read).unwrap();
    let [readers] = read.as_object().unwrap().values().collect::<Vec<_>>()[..] else {
        panic!("{read}");
    };
    let own = format!("{HOST}~{id}");
    assert_eq!(readers, &json!({ own: 1 }));
}

fn obeys_a_refusal_of_a_mixed_commit(client: Client) {
    let session = client.session();
    let refused = session.hook_of("PreToolUse", Some(COMMIT));
    let reason = native::refusal(&refused["reply"]);
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
    let results = session.results();
    let [told, went_on] = &results[..] else {
        panic!("two results: {results:?}");
    };
    assert!(told.contains(&reason), "the agent was told: {told}");
    // The call after it is left to Copilot, which ran it.
    let left = session.hook_of("PreToolUse", Some(NAMES_ITSELF));
    assert_eq!(left["reply"], json!({}), "{left}");
    assert!(went_on.contains("in="), "{went_on}");
    assert_eq!(
        commits(&session.repo),
        session.before,
        "the commit was made"
    );
}

/// The plugins the client listed after each command that turned the plugin off or removed it, each by
/// its name, its marketplace and whether it is on, but for those the client itself brings.
fn listed(session: &Session) -> Value {
    let lists = session.seen["listed"].as_array().unwrap().iter();
    let installed = |list: &Value| -> Value {
        let plugins = list.as_array().unwrap().iter();
        plugins
            .filter(|plugin| plugin["source"] != "builtin")
            .map(|plugin| json!([plugin["name"], plugin["marketplace"], plugin["enabled"]]))
            .collect()
    };
    lists.map(installed).collect()
}

/// Asserts that the client lists `left` after each of `commands`, and that a new session then has
/// nothing of the plugin.
fn leaves_no_skill_and_no_hook(client: Client, commands: &str, left: &Value) {
    let session = client.session_after(commands, None, project());
    assert_eq!(listed(&session), *left);
    for name in ["loft-spec", "yard"] {
        assert_eq!(session.skills(name), [], "{name}");
    }
    assert!(session.hooks().is_empty(), "{:?}", session.hooks());
    for request in session.requests() {
        assert!(!request.join("\n").contains("Yard caller"));
    }
    // Only the plugin's guard kept this commit from being made.
    assert_ne!(commits(&session.repo), session.before);
}

fn turned_off_leaves_nothing(client: Client) {
    leaves_no_skill_and_no_hook(client, TURN_OFF, &json!([[["loft", "ask-loft", false]]]));
}

fn removed_leaves_nothing(client: Client) {
    // A plugin of a marketplace on this machine stays listed until its marketplace goes.
    leaves_no_skill_and_no_hook(client, REMOVE, &json!([[["loft", "ask-loft", false]], []]));
}

/// Runs a session in a project set up for Claude Code, by a person who has its Loft plugin: the
/// project enables `loft@ask-loft` in the file Copilot reads too, as `loft init` has it do but for a
/// marketplace on this machine, and holds a hook of its own there.
fn stays_single_beside_claude_code(client: Client) {
    let repo = project();
    let ran = repo.0.home().join("claude-hook-ran");
    let own = format!("echo ran >> '{}'", ran.display());
    let shared = json!({
        "extraKnownMarketplaces":
            {"ask-loft": {"source": {"source": "directory", "path": checkout(&repo)}}},
        "enabledPlugins": {"loft@ask-loft": true},
        "hooks": {"Stop": [{"hooks": [{"type": "command", "command": own}]}]},
    });
    claude_plugin(&repo.0.home());
    let claude = repo.0.home().join(".claude");
    let before = snapshot(&claude);
    let session = client.session_after("", Some(&shared), repo);
    session.check_each_event_is_told_of_once();
    session.check_the_model_was_briefed_once();
    assert_eq!(session.skills("yard").len(), 1);
    assert!(
        snapshot(&claude) == before,
        "Claude Code's own files changed"
    );
    assert_eq!(fs::read_to_string(ran).unwrap(), "ran\n");
    let kept = fs::read_to_string(session.repo.0.0.join(".claude/settings.json")).unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept, shared);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_lists_both_skills_in_the_model_s_input() {
    lists_both_skills_in_the_model_s_input(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_the_start_hook_once_with_a_successful_reply() {
    runs_the_start_hook_with_a_successful_reply(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_gives_the_model_one_briefing_of_its_own_session() {
    gives_the_model_one_briefing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_does_not_make_a_commit_the_guards_refuse() {
    obeys_a_refusal_of_a_mixed_commit(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_no_skill_and_no_hook_of_a_plugin_turned_off() {
    turned_off_leaves_nothing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_no_skill_and_no_hook_of_a_plugin_removed() {
    removed_leaves_nothing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_one_set_of_hooks_in_a_project_that_enables_loft_for_claude_code() {
    stays_single_beside_claude_code(Client::Cli);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_lists_both_skills_in_the_model_s_input() {
    lists_both_skills_in_the_model_s_input(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_the_start_hook_once_with_a_successful_reply() {
    runs_the_start_hook_with_a_successful_reply(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_gives_the_model_one_briefing_of_its_own_session() {
    gives_the_model_one_briefing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_does_not_make_a_commit_the_guards_refuse() {
    obeys_a_refusal_of_a_mixed_commit(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_has_no_skill_and_no_hook_of_a_plugin_turned_off() {
    turned_off_leaves_nothing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_has_no_skill_and_no_hook_of_a_plugin_removed() {
    removed_leaves_nothing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_one_set_of_hooks_in_a_project_that_enables_loft_for_claude_code() {
    stays_single_beside_claude_code(Client::Code);
}
