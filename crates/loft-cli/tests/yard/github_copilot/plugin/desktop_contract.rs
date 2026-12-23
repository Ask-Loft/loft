//! The committed plugin in the Copilot CLI as the SDK in the macOS GitHub Copilot app starts it, in a
//! process of its own, run on demand against the `loft` under test. `runtime.mjs` tells that SDK to read
//! the project's settings, run its hooks, trust the folder and sign in to no account. The app itself is
//! never started, so nothing here speaks for its window, which was tried by hand. The project's own
//! `.github/copilot/settings.local.json` alone turns the plugin on, and each session is isolated as those of
//! `contract` are, whose harness and checks this suite shares. It stands apart so that neither suite needs
//! the other's clients. Run it with
//!
//! ```sh
//! LOFT_COPILOT_CONTRACT_DESKTOP_APP="/Applications/GitHub Copilot.app" \
//!   LOFT_COPILOT_CONTRACT_DESKTOP_CLI=/path/to/the/sdk/s/copilot \
//!   cargo nextest run -p loft-cli --run-ignored only \
//!   -E 'test(/yard::github_copilot::plugin::desktop_contract::/)'
//! ```

use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use software_plant::Clock;

use super::super::{HOST, context_of, native};
use super::LOCAL;
use super::contract::availability::{goes_on_without_a_loft, waits_until_it_is_asked};
use super::contract::client::{
    BRANCH, Client, NAMES_ITSELF, PROMPT, Session, Setup, commits, from_its_checkout, project, runs,
};
use super::contract::settings::{
    comes_from_the_checkout_beside_a_pin, stays_out_where_the_person_says_so,
};
use super::contract::usage::{counts_each_request_once, makes_up_no_tokens};
use super::contract::{
    check_the_caller_is_the_shell_s_session, check_the_plugin_ran_once,
    lists_both_skills_in_the_model_s_input, obeys_a_refusal_of_a_mixed_commit,
    runs_once_beside_claude_code, runs_the_start_hook_with_a_successful_reply,
};
use crate::common::repo::Repo;
use crate::common::served::{Served, free_port, log_at};
use crate::common::skill::operations::{ASKS, command_with};
use crate::common::snapshot::snapshot;
use crate::common::within;
use crate::common::yard::github_copilot::PLUGIN;
use crate::common::yard::{block, holder_at};
use crate::yard::grok_build::{COMMIT, SECRET, holds_none_of, queued_in, told};

const SDK: Client = Client::Desktop;

/// The call that creates the file `path` of `repo`, or replaces `before` in it, with [`SECRET`] words.
fn writes(repo: &Repo, path: &str, before: Option<&str>) -> Value {
    let path = repo.0.0.canonicalize().unwrap().join(path);
    match before {
        None => json!(["create", {"path": path, "file_text": SECRET}]),
        Some(before) => json!(["edit", {"path": path, "old_str": before, "new_str": SECRET}]),
    }
}

/// The text of the file `path` in `session`'s project, less the end of its last line.
fn text(session: &Session, path: &str) -> String {
    let text = fs::read_to_string(session.repo.0.0.join(path)).unwrap();
    text.trim_end().to_owned()
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_lists_both_skills_in_the_model_s_input() {
    lists_both_skills_in_the_model_s_input(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_runs_the_start_hook_once_with_a_successful_reply() {
    runs_the_start_hook_with_a_successful_reply(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_gives_the_model_one_briefing() {
    SDK.session().check_the_model_was_briefed_once();
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_names_the_briefed_session_to_the_agent_s_shell() {
    check_the_caller_is_the_shell_s_session(&SDK.session());
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_does_not_make_a_commit_the_guards_refuse() {
    obeys_a_refusal_of_a_mixed_commit(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_edits_and_creates_files_until_the_guards_refuse_one() {
    let repo = project();
    fs::write(repo.0.0.join("src/shelf.rs"), "before").unwrap();
    let calls = vec![
        writes(&repo, "src/shelf.rs", Some("before")),
        writes(&repo, "src/new.rs", None),
        // This one moves the agent to the work of `spec/`, where the next is refused.
        writes(&repo, "spec/new.md", None),
        writes(&repo, "src/late.rs", None),
        runs(NAMES_ITSELF),
    ];
    let session = SDK.session_of(Setup {
        calls,
        ..SDK.setup(repo)
    });
    for path in ["src/shelf.rs", "src/new.rs", "spec/new.md"] {
        assert_eq!(text(&session, path), SECRET, "{path}");
    }
    for allowed in [0, 1, 2, 4] {
        assert_eq!(session.reply_to_call("PreToolUse", allowed), &json!({}));
        assert_eq!(session.reply_to_call("PostToolUse", allowed), &json!({}));
    }
    let reason = native::refusal(session.reply_to_call("PreToolUse", 3));
    assert!(reason.contains("code-in-spec"), "{reason}");
    let results = session.results();
    assert_eq!(results.len(), 5, "{results:?}");
    assert!(results[3].contains(&reason), "{results:?}");
    assert!(!session.repo.0.0.join("src/late.rs").exists());
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_runs_the_plugin_that_local_settings_alone_turn_on() {
    let setup = SDK.setup(project());
    let from = from_its_checkout(&setup.repo);
    assert!(!setup.installed && setup.settings.len() == 1);
    let session = SDK.session_of(setup);
    check_the_plugin_ran_once(&session);
    assert_eq!(session.settings(LOCAL), from);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_runs_the_checkout_that_local_settings_name_beside_the_project_s_pinned_release()
 {
    comes_from_the_checkout_beside_a_pin(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_leaves_out_a_plugin_that_local_settings_turn_off_in_the_project()
 {
    stays_out_where_the_person_says_so(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_runs_one_set_of_hooks_beside_claude_code_s_settings() {
    runs_once_beside_claude_code(SDK, false);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_runs_one_set_of_hooks_beside_claude_code_s_settings_and_its_own_install()
 {
    runs_once_beside_claude_code(SDK, true);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_goes_on_with_a_notice_where_there_is_no_loft() {
    goes_on_without_a_loft(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_tells_the_agent_that_yard_waits_where_it_is_kept_on_request() {
    waits_until_it_is_asked(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_gives_one_briefing_once_the_person_asks_for_yard() {
    let repo = project();
    repo.git_ok(&["config", "loft.yard", "request"]);
    let session = SDK.session_of(Setup {
        prompt: "Use Yard",
        ..SDK.setup(repo)
    });
    let told = context_of(&session.hook("SessionStart")["reply"]);
    assert!(told.starts_with("Yard Client waits"), "{told}");
    session.check_the_model_was_briefed_once_by("UserPromptSubmit");
    // From then on the session is guarded, as one that waits isn't.
    native::refusal(&session.hook_of("PreToolUse", Some(COMMIT))["reply"]);
    assert_eq!(commits(&session.repo), session.before);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_leaves_its_caller_s_turn_and_calls_and_nothing_of_their_words()
{
    let repo = project();
    let calls = vec![
        runs(COMMIT),
        writes(&repo, "src/new.rs", None),
        runs(NAMES_ITSELF),
    ];
    let session = SDK.session_of(Setup {
        calls,
        ..SDK.setup(repo)
    });
    // They wait for a page server, since the project's person stopped it.
    let events = queued_in(&session.repo.0, HOST, session.id());
    let whole = [
        "turn.start",
        "tool.start call_0",
        "guard",
        "tool.end call_0",
        "tool.start call_1",
        // The first edit of code with no approved plan is told of, once.
        "guard",
        "tool.end call_1",
        "tool.start call_2",
        "tool.end call_2",
        "turn.end",
    ];
    // What Loft reads of `spec/` by itself, beside the turn and its calls, is told of too.
    let mut turn_and_calls = events.clone();
    turn_and_calls.retain(|event| event["kind"] != "spec.state");
    assert_eq!(told(&turn_and_calls), whole);
    let turn = &events[0]["turn"];
    assert!(turn.is_string(), "{events:?}");
    for event in &events {
        assert_eq!(event["host"], HOST, "{event}");
        assert_eq!(event["session"], session.id(), "{event}");
        assert!(event["agent"].is_null(), "{event}");
        assert!(
            event["kind"] == "guard" || event["turn"] == *turn,
            "{event}"
        );
    }
    let ends = events.iter().filter(|event| event["kind"] == "tool.end");
    let failed: Vec<&Value> = ends.map(|event| &event["failed"]).collect();
    // The runtime calls a command that failed a success, so its end says neither.
    assert_eq!(failed, [&json!(true), &json!(false), &Value::Null]);
    // Each of these reached a hook, and none is kept, for this session or for any other.
    let id = session.id();
    let shown = format!("in={id}");
    let private = [PROMPT, COMMIT, "COPILOT_AGENT_SESSION_ID", SECRET, &shown];
    let given = Value::from(session.hooks().to_vec()).to_string();
    for private in private {
        assert!(given.contains(private), "no hook was given {private}");
    }
    let (home, tree) = (session.repo.0.home(), &session.repo.0.0);
    let kept = [
        home.join(".yard"),
        tree.join(".yard"),
        tree.join(".git/yard"),
    ];
    holds_none_of(kept.iter().flat_map(|kept| snapshot(kept)), &private);
    let sessions = fs::read_dir(home.join(".yard").join(HOST)).unwrap();
    let sessions = sessions.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert_eq!(sessions.collect::<Vec<_>>(), [id]);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_has_each_model_request_counted_once_before_the_call_it_asked_for()
 {
    counts_each_request_once(SDK);
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_has_no_tokens_made_up_for_a_model_that_tells_none() {
    makes_up_no_tokens(SDK);
}

/// A page server for the client that works in `repo`, under real git and the system's own clock.
fn serves(repo: &Repo) -> Served {
    let port = free_port();
    let mut command = repo.0.command_under_real_git(&Clock::system());
    command.args(["yard", "serve", "--port", &port.to_string()]);
    command.args(["--format", "json"]).stdout(Stdio::piped());
    Served::of(command.spawn().unwrap(), port, repo.0.home())
}

/// Answers on the page `served` the question of the agent that works in `tree`, once the agent's third
/// call holds its submission: the wait before it has ended by then.
fn answers_the_second_wait(served: &Served, tree: &str) {
    const LIMIT: Duration = Duration::from_secs(40);
    let events = served.home.join(".yard/events");
    let begun = || {
        let logs = events.is_dir().then(|| snapshot(&events));
        logs.is_some_and(|logs| {
            let mut logs = logs.values().map(|log| String::from_utf8_lossy(log));
            logs.any(|log| log.contains(r#""call":"call_2""#))
        })
    };
    assert!(within(LIMIT, begun), "the agent made no third call");
    let log = log_at(served, tree, BRANCH);
    let submission = log["submissions"][0]["open"][0]["key"].as_str().unwrap();
    let waits = || holder_at(Path::new(tree), submission).exists();
    assert!(within(LIMIT, waits), "no wait holds {submission}");
    let answers = json!([{"block": "which", "labels": ["Two"]}]);
    let page = json!({"tree": tree, "branch": BRANCH, "answers": answers});
    let answered = served.post_as_page("/api/answer", &page);
    let body = String::from_utf8_lossy(&answered.body);
    assert_eq!(answered.status, 200, "{body}");
}

#[test]
#[ignore = "requires the GitHub Copilot app for macOS named by LOFT_COPILOT_CONTRACT_DESKTOP_APP, the Copilot CLI of its SDK named by LOFT_COPILOT_CONTRACT_DESKTOP_CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_cli_under_the_app_s_sdk_s_agent_waits_in_its_shell_for_the_answer_the_person_gives_on_the_page()
 {
    let repo = project();
    fs::write(repo.0.0.join("asks.json"), ASKS).unwrap();
    // The page takes an answer from the person git names.
    repo.git_ok(&["config", "user.name", "Ada Reader"]);
    repo.git_ok(&["config", "user.email", "ada@example.com"]);
    let tree = repo.0.0.canonicalize().unwrap().display().to_string();
    let served = serves(&repo);
    // The skill's own commands, but for how long they wait.
    let said = |operation, values: &[_]| {
        let own = [&[("=SESSION", "={SESSION}")], values].concat();
        runs(&command_with(PLUGIN, operation, &own))
    };
    let waits = |limit| said("wait", &[("KEY", "{KEY}"), ("--timeout 540", limit)]);
    let asks = [("--input -", "--input asks.json --send"), ("REVISION", "1")];
    let setup = Setup {
        calls: vec![
            said("write", &asks),
            waits("--timeout 0"),
            waits("--timeout 20"),
        ],
        ..SDK.setup(repo)
    };
    let session = thread::scope(|scope| {
        scope.spawn(|| answers_the_second_wait(&served, &tree));
        SDK.session_of(setup)
    });
    let results = session.results();
    let [asked, pending, settled] = &results[..] else {
        panic!("three results: {results:?}");
    };
    assert!(asked.contains(r#""outcome":"written""#), "{asked}");
    assert!(pending.contains(r#""outcome":"pending""#), "{pending}");
    assert!(settled.contains(r#""outcome":"answered""#), "{settled}");
    assert!(settled.contains(r#""labels":["Two"]"#), "{settled}");
    assert!(settled.contains(r#""takenUp":false"#), "{settled}");
    let log = log_at(&served, &tree, BRANCH);
    let which = block(&log, "which");
    assert_eq!(which["answer"]["channel"], "page", "{which}");
    let own = json!({"host": HOST, "session": session.id()});
    assert_eq!(which["version"]["act"]["by"], own, "{which}");
}
