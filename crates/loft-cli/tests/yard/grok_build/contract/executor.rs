//! The hooks the installed Agents Window runs, on demand: the application's own executor of the
//! hooks files on disk, which the client's conversations run their hooks through, given the hooks
//! the setup tool writes and the `loft` under test. Run it with
//!
//! ```sh
//! LOFT_GROK_CONTRACT_APP="/Applications/Grok Build.app" cargo nextest run -p loft-cli \
//!   --run-ignored only -E 'test(/yard::grok_build::contract::executor::/)'
//! ```
//!
//! Neither the application nor its daemon is started; `docs/yard.md` says what a live window was
//! seen to do. The executor and what it runs reach no network, write only in the test's directories
//! and read nothing of the person's own settings.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{Value, json};

use super::super::activity::usage::{TOOK, counts};
use super::super::native::{Client, merged};
use super::super::{
    COMMIT, HOOK, WINDOW, WINDOW_VERSION, agent_shell, keeps_none_of, kept, open, queued, refusing,
    requests, told,
};
use super::application;
use crate::common::yard::events::tokens;
use crate::common::yard::grok_build::{
    claude_settings, earlier_hooks, hooks_files, three_plugins, user_hooks,
};
use crate::common::yard::{BRANCH, Yard};
use crate::common::{stderr, workspace};

/// The person's folders and files that hold settings of theirs an agent's client reads.
const PERSONAL: [&str; 6] = [
    ".cursor",
    ".claude",
    ".grok",
    ".codex",
    ".yard",
    ".gitconfig",
];

/// The profile the executor runs under; the last rule that matches decides.
fn sandbox(yard: &Yard) -> String {
    let own = std::env::home_dir().unwrap();
    let held = PERSONAL.map(|name| format!("(subpath \"{}\")", own.join(name).display()));
    let ours = [
        yard.scratch.0.clone(),
        yard.scratch.home(),
        yard.scratch.plant(),
    ];
    let ours = ours.map(|path| format!("(subpath \"{}\")", path.canonicalize().unwrap().display()));
    format!(
        "(version 1)(allow default)(deny network*)(deny file-read-data {})(deny file-write*)\
         (allow file-write* {} (literal \"/dev/null\") (literal \"/dev/tty\"))",
        held.join(" "),
        ours.join(" "),
    )
}

/// What the executor made of `steps`, each a step with its request, in the home of `yard`, whose
/// search path finds the `loft` in `bin`.
fn executed(yard: &Yard, bin: &Path, steps: &[(&str, Value)]) -> Value {
    let home = yard.scratch.home().canonicalize().unwrap();
    let [made] = <[Value; 1]>::try_from(executed_in(yard, bin, steps, &[home])).unwrap();
    made
}

/// What the executor made of `steps` with the hooks of each of `homes`, which lie in the home of
/// `yard`.
fn executed_in(yard: &Yard, bin: &Path, steps: &[(&str, Value)], homes: &[PathBuf]) -> Vec<Value> {
    let line = "node=$(PATH=\"$OUTER_PATH\" command -v node) && PATH=\"$LOFT_BIN:$PATH\" \
                exec /usr/bin/sandbox-exec -p \"$PROFILE\" \"$node\" \"$SCRIPT\" \"$APPLICATION\" \
                \"$PWD\" \"$@\"";
    let script = "crates/loft-cli/tests/yard/grok_build/contract/executor.cjs";
    let home = yard.scratch.home().canonicalize().unwrap();
    let mut child = agent_shell(yard, "loft", line, None)
        .current_dir(yard.scratch.0.canonicalize().unwrap())
        .env("HOME", &home)
        // The client's shell gives a hook its input through a file it makes at this prefix.
        .env("TMPPREFIX", home.join("zsh"))
        .env("OUTER_PATH", std::env::var_os("PATH").unwrap())
        .env("LOFT_BIN", bin)
        .env("PROFILE", sandbox(yard))
        .env("SCRIPT", workspace().join(script))
        .env("APPLICATION", application())
        .arg("sh")
        .args(homes)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let steps = steps.iter();
    let steps: Vec<Value> = steps
        .map(|(step, request)| json!({"step": step, "request": request}))
        .collect();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(json!(steps).to_string().as_bytes())
        .unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let mut made: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(made["version"], WINDOW_VERSION, "review the contract's pin");
    serde_json::from_value(made["made"].take()).unwrap()
}

/// What the client gives the executor for `event`s of one conversation: a start, whose generation
/// has no id yet, a turn that checks the status, tries a commit and fails a read, and its end. The
/// executor adds the event's name, the workspace and the fields it takes from the client itself.
fn conversation(background: bool) -> Vec<(&'static str, Value)> {
    let request = |more: Value| {
        let mut request = json!({"conversation_id": "s2", "session_id": "s2",
            "generation_id": "turn-one", "model": "a-model"});
        let more = more.as_object().unwrap().clone();
        request.as_object_mut().unwrap().extend(more);
        request
    };
    let shell = |call: &str, line: &str| {
        json!({"tool_name": "Shell", "tool_use_id": call,
            "tool_input": {"command": line, "cwd": ""}})
    };
    let mut ran = shell("status", "git status --short");
    ran["tool_output"] = json!("{\"output\":\"\",\"exitCode\":0}");
    let read = json!({"tool_name": "Read", "tool_use_id": "read",
        "tool_input": {"file_path": "none"}, "error_message": "gone", "failure_type": "error",
        "is_interrupt": false});
    let start = json!({"generation_id": "", "is_background_agent": background,
        "composer_mode": "agent"});
    vec![
        ("sessionStart", request(start)),
        (
            "beforeSubmitPrompt",
            request(json!({"prompt": "Commit both", "attachments": []})),
        ),
        ("preToolUse", request(shell("status", "git status --short"))),
        ("postToolUse", request(ran)),
        ("preToolUse", request(shell("commit", COMMIT))),
        ("postToolUseFailure", request(read)),
        (
            "stop",
            request(merged(
                json!({"status": "completed", "loop_count": 0}),
                &counts(TOOK),
            )),
        ),
        (
            "sessionEnd",
            request(json!({"reason": "user_close", "is_background_agent": background})),
        ),
    ]
}

/// A repository at the guards' `level` with Yard Log open and a next commit they refuse. No session
/// of the client has started in it, so that a conversation starts by the executor's hooks alone.
fn committing(level: &str) -> Yard {
    let mut yard = refusing(open());
    yard.git = yard.git.with_config("loft.guards", level);
    yard
}

/// A folder of the scratch home that holds the `loft` under test, under its own name.
fn bin(yard: &Yard) -> PathBuf {
    let bin = yard.scratch.home().canonicalize().unwrap().join("bin");
    fs::create_dir_all(&bin).unwrap();
    symlink(env!("CARGO_BIN_EXE_loft"), bin.join("loft")).unwrap();
    bin
}

fn setup(yard: &Yard, action: &str) {
    let output = user_hooks(&yard.scratch.home(), &[action]);
    assert!(output.status.success(), "{action}: {}", stderr(&output));
}

/// The client's reply in `made` to `step`, of the tool call `call` where the step is of one; null
/// where no hook gave one.
fn reply<'a>(made: &'a Value, step: &str, call: Option<&str>) -> &'a Value {
    let mut replies = made["replies"].as_array().unwrap().iter();
    let given = replies.find(|given| given["step"] == step && given["call"].as_str() == call);
    &given.unwrap()["reply"]
}

/// That `made` ran one hook for each of `steps`, the person's own, and each of them succeeded.
fn assert_each_ran_once(made: &Value, steps: &[(&str, Value)]) {
    let command = format!("loft yard {}", HOOK.join(" "));
    let each = steps.iter().map(|(step, _)| {
        json!({"step": step, "source": "user", "command": command, "exitCode": 0,
            "stderr": ""})
    });
    assert_eq!(made["runs"], json!(each.collect::<Vec<Value>>()));
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_runs_each_user_hook_once_briefs_the_agent_and_refuses_a_mixed_commit()
 {
    let yard = committing("enforce");
    let bin = bin(&yard);
    let steps = conversation(false);
    // The three plugins alone, an earlier one's hooks included, give the executor nothing to run.
    let own = three_plugins(&yard.scratch.home());
    earlier_hooks(&own);
    let nothing = |made: &Value| {
        assert_eq!(made["hooked"], json!([]));
        assert_eq!(made["runs"], json!([]));
        let mut replies = made["replies"].as_array().unwrap().iter();
        assert!(replies.all(|given| given["reply"].is_null()));
    };
    nothing(&executed(&yard, &bin, &steps));
    fs::remove_dir_all(own.join("hooks")).unwrap();

    // The hooks of the person's own file run once each, beside the plugins of all three clients.
    setup(&yard, "install");
    let made = executed(&yard, &bin, &steps);
    assert_each_ran_once(&made, &steps);
    let briefing = reply(&made, "sessionStart", None)["additional_context"].as_str();
    let briefing = briefing.unwrap();
    for told in ["--host grok-build --session=s2", BRANCH, "at revision 1"] {
        assert!(briefing.contains(told), "{told}: {briefing}");
    }
    assert_eq!(
        reply(&made, "preToolUse", Some("status")),
        &Client::Window.allowed()
    );
    let reason = Client::Window.refusal(reply(&made, "preToolUse", Some("commit")));
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
    let kept = told(&queued(&yard, WINDOW, "s2"));
    assert_eq!(
        kept,
        [
            "turn.start",
            "tool.start status",
            "tool.end status",
            "tool.start commit",
            "guard",
            "tool.end commit",
            "tool.end read",
            "request",
            "turn.end"
        ]
    );

    // Once they are taken out the executor has nothing to run again.
    setup(&yard, "remove");
    nothing(&executed(&yard, &bin, &steps));
    assert_eq!(told(&queued(&yard, WINDOW, "s2")), kept);
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_lets_the_commit_go_on_without_a_refusal_and_runs_a_second_registration_too()
 {
    // The refusal is the guard's: at a level that only warns, the same call goes on.
    let yard = committing("warn");
    let bin = bin(&yard);
    let steps = conversation(false);
    setup(&yard, "install");
    let made = executed(&yard, &bin, &steps);
    assert_each_ran_once(&made, &steps);
    assert_eq!(
        reply(&made, "preToolUse", Some("commit")),
        &Client::Window.allowed()
    );

    // A background agent is given no caller, and nothing judges its calls.
    let yard = committing("enforce");
    setup(&yard, "install");
    let background = conversation(true);
    let made = executed(&yard, &bin, &background);
    assert_each_ran_once(&made, &background);
    assert_eq!(reply(&made, "sessionStart", None), &json!({}));
    assert_eq!(
        reply(&made, "preToolUse", Some("commit")),
        &Client::Window.allowed()
    );

    // Without `loft` on the client's search path each hook fails, and the client lets calls go on.
    let made = executed(&yard, &yard.scratch.home(), &steps);
    let runs = made["runs"].as_array().unwrap();
    assert!(runs.iter().all(|run| run["exitCode"] == 127), "{runs:?}");
    assert_eq!(reply(&made, "preToolUse", Some("commit")), &json!(null));

    // The client imports the hooks of Claude Code's settings: another spelling of the command, in one
    // string or with its arguments apart, runs beside the first, and stops an install.
    let loft = bin.join("loft");
    let whole = format!("'{}' yard hook --provider grok-build", loft.display());
    let apart = json!({"type": "command", "command": loft,
        "args": ["yard", "hook", "--provider", "grok-build"]});
    let settings = yard.scratch.home().join(".claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let stop: Vec<_> = steps
        .into_iter()
        .filter(|(step, _)| *step == "stop")
        .collect();
    for hook in [json!({"type": "command", "command": whole}), apart] {
        fs::write(&settings, claude_settings(&hook)).unwrap();
        let made = executed(&yard, &bin, &stop);
        let sources = made["runs"].as_array().unwrap().iter();
        let sources: BTreeSet<&str> = sources.map(|run| run["source"].as_str().unwrap()).collect();
        assert_eq!(sources, BTreeSet::from(["claude-user", "user"]));
        assert_eq!(made["runs"].as_array().unwrap().len(), 2);
        let output = user_hooks(&yard.scratch.home(), &["install"]);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    }
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_takes_each_hooks_file_the_tool_takes_and_still_does_after_an_install()
 {
    let yard = committing("enforce");
    let bin = bin(&yard);
    let whole = yard.scratch.home().canonicalize().unwrap();
    // Each file as it is, then once the hooks were installed in it and once they were taken out.
    let (mut homes, mut runs) = (Vec::new(), Vec::new());
    for (taken, text) in hooks_files() {
        let actions = [&[][..], &["install"], &["install", "remove"]];
        let states = if taken { &actions[..] } else { &actions[..1] };
        for actions in states {
            let home = whole.join(format!("state-{}", homes.len()));
            fs::create_dir_all(home.join(".cursor")).unwrap();
            fs::write(home.join(".cursor/hooks.json"), &text).unwrap();
            for action in *actions {
                let output = user_hooks(&home, &[action]);
                assert!(output.status.success(), "{text}: {}", stderr(&output));
            }
            homes.push(home);
            runs.push((usize::from(taken) + actions.len() % 2, text.clone()));
        }
    }
    let end = [("sessionEnd", json!({"conversation_id": "s2"}))];
    let made = executed_in(&yard, &bin, &end, &homes);
    assert_eq!(made.len(), runs.len());
    for (made, (expected, text)) in made.iter().zip(runs) {
        assert_eq!(made["runs"].as_array().unwrap().len(), expected, "{text}");
    }
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_briefs_and_guards_a_conversation_whose_prompt_comes_before_its_start()
 {
    let yard = committing("enforce");
    setup(&yard, "install");
    let mut steps = conversation(false);
    // A live window may send the first prompt of a conversation, then its start.
    steps.swap(0, 1);
    let made = executed(&yard, &bin(&yard), &steps);
    assert_each_ran_once(&made, &steps);
    let briefing = reply(&made, "sessionStart", None)["additional_context"].to_string();
    assert!(briefing.contains("--session=s2"), "{briefing}");
    Client::Window.refusal(reply(&made, "preToolUse", Some("commit")));
    let kept = told(&queued(&yard, WINDOW, "s2"));
    assert_eq!(kept.first().unwrap(), "tool.start status", "{kept:?}");
    assert_eq!(kept.last().unwrap(), "turn.end", "{kept:?}");
    // Its first turn wasn't served from its prompt on.
    assert!(!kept.contains(&"request".to_owned()), "{kept:?}");
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_hands_on_the_counts_of_a_stop_which_are_told_of_once_and_not_the_answer_s()
 {
    let yard = committing("enforce");
    let bin = bin(&yard);
    setup(&yard, "install");
    let mut steps = conversation(false);
    // The client counts the turn as its answer ends too, for which the person's file has no hook.
    let at = steps.iter().position(|(step, _)| *step == "stop").unwrap();
    let answer = merged(
        steps[at].1.clone(),
        &json!({"text": "SECRET", "status": null}),
    );
    let without = steps.clone();
    steps.insert(at, ("afterAgentResponse", answer));
    let made = executed(&yard, &bin, &steps);
    assert_each_ran_once(&made, &without);
    let events = queued(&yard, WINDOW, "s2");
    let groups: Vec<_> = (requests(&events).into_iter())
        .map(|group| (&group["tokens"], &group["group"], &group["model"]))
        .collect();
    let (tokens, unsaid) = (tokens(74, 33, 0, 19), json!({}));
    assert_eq!(groups, [(&tokens, &unsaid, &json!("a-model"))]);
    keeps_none_of(&yard, &["SECRET"]);
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_executor_gives_a_conversation_without_a_start_no_caller_and_no_activity()
{
    let yard = committing("enforce");
    setup(&yard, "install");
    let bin = bin(&yard);
    let mut steps = conversation(false);
    // As the editor's sidebar may send them: every hook of the turn, and no start. The conversation's
    // end, which would refuse the caller by itself, is left out.
    let start = steps.remove(0);
    let (end, _) = steps.pop().unwrap();
    assert_eq!(end, "sessionEnd");
    let read = || yard.run(&["read", "--mark-read", "--host", WINDOW, "--session", "s2"]);
    let [before, _] = kept(&yard);
    let made = executed(&yard, &bin, &steps);
    assert_each_ran_once(&made, &steps);
    for call in ["status", "commit"] {
        assert_eq!(
            reply(&made, "preToolUse", Some(call)),
            &Client::Window.allowed()
        );
    }
    assert!(!made["replies"].to_string().contains("Yard caller"));
    assert_eq!(read().status.code(), Some(1));
    assert_eq!(kept(&yard)[0], before);
    // Its start makes it a caller.
    executed(&yard, &bin, &[start]);
    assert!(read().status.success());
}
