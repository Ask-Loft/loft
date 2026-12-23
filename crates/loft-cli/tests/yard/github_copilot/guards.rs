//! The guards over the tool calls of either client: a refusal in the runtime's own words, which
//! neither an unwritable state nor an unreachable page server lifts, an empty reply to every other
//! judgment, and the calls that are no main agent's or no served session's.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::identity::another;
use super::native::{CLIENTS, COMMIT, Client, LEVELS, all, refusal, waiting};
use super::{HOST, SHELL_SESSION, but, context, open, prompt, reply, start, with};
use crate::common::Scratch;
use crate::common::yard::events::{breaches, merged};
use crate::common::yard::{ASK, Yard, document, on_head};
use crate::yard::agents::on_request;
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{
    CODE, SPEC, kept, refusing, silent_server, staged_in, state, state_path, told,
};

const MIXED: &str = "spec-and-code-in-one-commit";

/// A repository at the guards' `level` whose next commit holds `spec/` and code, with the working
/// stage of session `s2`, of which no start was heard.
fn staged(level: &str) -> Yard {
    staged_in(open(), HOST, level)
}

fn judged(rule: &str, response: &str) -> (String, String) {
    (rule.to_owned(), response.to_owned())
}

#[test]
fn a_refused_edit_or_commit_is_denied_with_the_reason_with_no_start_heard() {
    for client in CLIENTS {
        let yard = staged("enforce");
        let begins = |call, tool| reply(&yard, &client.begins(&yard, "s2", call, tool));
        let commit = refusal(&begins("one", COMMIT));
        assert!(commit.contains(MIXED), "{commit}");
        // An edit under `spec/`, which only its waiting activity tells of, moves the agent to `spec`.
        assert_eq!(begins("two", Tool::Writes(SPEC)), json!({}));
        for (call, tool) in [
            ("three", Tool::Writes(CODE)),
            ("four", Tool::Replaces(CODE)),
        ] {
            let edit = refusal(&begins(call, tool));
            assert!(edit.contains("code-in-spec"), "{edit}");
        }
        assert_eq!(begins("five", Tool::Runs("ls src")), json!({}));
        assert_eq!(begins("six", Tool::Searches(CODE)), json!({}));
        // The session's own command is held by the same waiting edit, and no other session's is.
        let next = r#"[{"id": "next", "kind": "stage", "title": "Next", "status": "active"}]"#;
        let write = |session| {
            let args = ["write", "--host", HOST, "--session", session];
            document("write", &yard.run_with(&args, next))
        };
        let held = write("s2");
        assert_eq!(held["errors"][0]["kind"], "guard", "{held}");
        assert_eq!(write("s3")["outcome"], "written");
    }
}

#[test]
fn a_breach_the_level_lets_through_leaves_copilot_s_own_checks_in_force_and_is_kept() {
    for client in CLIENTS {
        for (level, response) in [("warn", "told"), ("record", "recorded")] {
            let yard = staged(level);
            all(
                &yard,
                &[
                    client.begins(&yard, "s2", "one", COMMIT),
                    client.begins(&yard, "s2", "two", Tool::Writes(SPEC)),
                    client.begins(&yard, "s2", "three", Tool::Replaces(CODE)),
                ],
            );
            let events = waiting(&yard);
            let kept = [MIXED, "code-in-spec"].map(|rule| judged(rule, response));
            assert_eq!(breaches(&events), kept, "{client:?}");
            let whole = [
                "tool.start one",
                "guard",
                "tool.start two",
                "tool.start three",
                "guard",
            ];
            assert_eq!(told(&events), whole, "a call that goes on has not ended");
        }
    }
}

#[test]
fn a_call_that_names_no_id_is_held_to_the_guards_and_is_no_activity() {
    for client in CLIENTS {
        let yard = staged("enforce");
        let unnamed = |tool, id: Option<Value>| {
            let hook = client.begins(&yard, "s2", "call", tool);
            reply(&yard, &with(hook, &[("tool_use_id", id)]))
        };
        for id in [None, Some(json!(null)), Some(json!("")), Some(json!(" "))] {
            refusal(&unnamed(COMMIT, id));
        }
        all(
            &yard,
            &[client.begins(&yard, "s2", "spec", Tool::Writes(SPEC))],
        );
        refusal(&unnamed(Tool::Replaces(CODE), None));
        let mut whole = vec!["guard"; 6];
        whole[4] = "tool.start spec";
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
    }
}

#[test]
fn the_guards_follow_the_branch_and_the_directory_each_call_is_made_in() {
    for client in CLIENTS {
        let mut yard = refusing(open());
        let commit = |call: &str| client.begins(&yard, "s2", call, COMMIT);
        let [one, two, three, four] = ["one", "two", "three", "four"].map(commit);
        refusal(&reply(&yard, &one));
        // A branch with no Yard Log has no guard, until it is given one.
        yard.git = on_head("feat/other").with("M ", SPEC).with("M ", CODE);
        assert_eq!(reply(&yard, &two), json!({}), "{client:?}");
        yard.write("s1", ASK, &[]);
        refusal(&reply(&yard, &three));
        // Another worktree, whose own branch has none, and this one again.
        let there = Scratch::with_reading_list();
        let there = there.0.canonicalize().unwrap();
        assert_eq!(reply(&yard, &but(&four, "cwd", json!(there))), json!({}));
        refusal(&reply(
            &yard,
            &merged(four, &json!({"tool_use_id": "five"})),
        ));
        let events = waiting(&yard);
        let dirs = events.iter().filter(|event| event["call"] == "four");
        assert!(
            dirs.map(|event| &event["dir"]).eq([&json!(there)]),
            "{events:?}"
        );
    }
}

/// Everything a session does after its start, a commit the guards refuse a main agent among it.
fn work(client: Client, yard: &Yard) -> Vec<Value> {
    vec![
        client.prompt(yard, "s2", 1, "Go on"),
        client.begins(yard, "s2", "one", COMMIT),
        client.ran(yard, "s2", ("one", COMMIT), &json!({})),
        client.begins(yard, "s2", "two", Tool::Writes(CODE)),
        client.failed(yard, "s2", "two", Tool::Writes(CODE)),
        client.stop(yard, "s2"),
        client.session_end(yard, "s2"),
    ]
}

#[test]
fn a_subagent_or_an_ambiguous_actor_is_not_judged_and_leaves_the_main_agent_no_activity() {
    let yard = refusing(open());
    let before = kept(&yard);
    for client in CLIENTS {
        for fields in another() {
            for hook in work(client, &yard) {
                let hook = merged(hook, &fields);
                assert_eq!(reply(&yard, &hook), json!({}), "{hook}");
            }
        }
    }
    assert_eq!(kept(&yard), before);
    // The main agent of the same session is.
    refusal(&reply(&yard, &work(CLIENTS[0], &yard)[1]));
}

#[test]
fn a_session_outside_loft_or_one_that_waits_to_be_asked_is_neither_judged_nor_recorded() {
    for client in CLIENTS {
        let outside = refusing(Yard::new());
        all(&outside, &work(client, &outside));
        assert!(!outside.scratch.home().join(".yard").exists());
        let yard = on_request::waiting(refusing(open()));
        let before = kept(&yard);
        all(&yard, &work(client, &yard));
        assert_eq!(kept(&yard), before, "{client:?}");
        // Once it asks, it is judged, and another session that did not is not.
        context(&yard, &prompt(&yard, "s2", "Use Yard"));
        assert_eq!(told(&waiting(&yard)), ["turn.start"], "{client:?}");
        refusal(&reply(&yard, &client.begins(&yard, "s2", "one", COMMIT)));
        all(&yard, &[client.begins(&yard, "s3", "one", COMMIT)]);
    }
}

/// [`staged`] with a specification in its tree, at the commit `c0` of neither.
fn watched() -> Yard {
    let mut yard = staged("enforce");
    fs::create_dir(yard.scratch.0.join("spec")).unwrap();
    fs::write(yard.scratch.0.join("spec/loftspec.yaml"), "").unwrap();
    yard.git = yard.git.committed("c0", &["README.md"]);
    yard
}

/// A script, and a commit whose words a call leaves out, which no guard reads whole.
fn unread(client: Client, yard: &Yard) -> [Value; 2] {
    let script = client.begins(yard, "s2", "script", Tool::Runs("sh save.sh"));
    let unsaid = but(&script, "tool_input", json!({"description": "git commit"}));
    [script, unsaid]
}

#[test]
fn a_mixed_commit_no_guard_could_read_is_recorded_by_the_result_of_that_very_call() {
    for client in CLIENTS {
        for at in 0..2 {
            let mut yard = watched();
            all(&yard, &[unread(client, &yard)[at].clone()]);
            yard.git = yard.git.committed("c1", &[SPEC, CODE]);
            let script = Tool::Runs("sh save.sh");
            all(
                &yard,
                &[client.ran(&yard, "s2", ("other", script), &json!({}))],
            );
            assert_eq!(
                breaches(&waiting(&yard)),
                [],
                "{client:?}: another call's result"
            );
            let ran = client.ran(&yard, "s2", ("script", script), &json!({}));
            all(&yard, &[ran.clone(), ran]);
            let events = waiting(&yard);
            assert_eq!(breaches(&events), [judged(MIXED, "recorded")], "{client:?}");
            let guard = events.iter().find(|event| event["kind"] == "guard");
            assert_eq!(guard.unwrap()["commit"], "c1");
        }
    }
}

#[test]
fn a_result_that_comes_once_the_next_prompt_did_tells_of_no_commit_in_the_new_turn() {
    let script = Tool::Runs("sh save.sh");
    let recorded = |commit| (judged(MIXED, "recorded"), json!(commit));
    for client in CLIENTS {
        let mut yard = watched();
        let prompt = |yard: &Yard, at| all(yard, &[client.prompt(yard, "s2", at, "Go on")]);
        let begins = |yard: &Yard| all(yard, &[client.begins(yard, "s2", "script", script)]);
        let ran = |yard: &Yard| {
            all(
                yard,
                &[client.ran(yard, "s2", ("script", script), &json!({}))],
            );
        };
        let found = |yard: &Yard| -> Vec<_> {
            let events = waiting(yard);
            let guards = events.iter().filter(|event| event["kind"] == "guard");
            let commits = guards.map(|event| event["commit"].clone());
            breaches(&events).into_iter().zip(commits).collect()
        };
        // In its own turn the result tells of the commit.
        prompt(&yard, 1);
        begins(&yard);
        yard.git = yard.git.committed("c1", &[SPEC, CODE]);
        ran(&yard);
        assert_eq!(found(&yard), [recorded("c1")], "{client:?}");
        // The next call's result comes a prompt late.
        prompt(&yard, 2);
        begins(&yard);
        yard.git = yard.git.committed("c2", &[SPEC, CODE]);
        prompt(&yard, 3);
        let before = waiting(&yard);
        ran(&yard);
        assert_eq!(waiting(&yard), before, "{client:?}: a late result");
        // Nor does a call of the new turn that has the same id take that commit for its own.
        begins(&yard);
        ran(&yard);
        assert_eq!(found(&yard), [recorded("c1")], "{client:?}: the id again");
        prompt(&yard, 4);
        begins(&yard);
        yard.git = yard.git.committed("c3", &[SPEC, CODE]);
        ran(&yard);
        let whole = [recorded("c1"), recorded("c3")];
        assert_eq!(found(&yard), whole, "{client:?}: its own commit");
    }
}

#[test]
fn the_main_agent_s_shell_cannot_act_for_another_agent_of_its_session_at_any_level() {
    let session = [
        "--session=s2".to_owned(),
        format!("--session \"${SHELL_SESSION}\""),
        format!("--session=${{{SHELL_SESSION}:?}}"),
    ];
    for (client, level) in LEVELS {
        let mut yard = open();
        yard.git = yard.git.with_config("loft.guards", level);
        for (at, session) in session.iter().enumerate() {
            let line =
                |more: &str| format!("loft yard task --release --host {HOST} {session} {more}");
            let another = line("--agent w1 --agent-type worker");
            let call = format!("another-{at}");
            let hook = client.begins(&yard, "s2", &call, Tool::Runs(&another));
            let words = refusal(&reply(&yard, &hook));
            assert!(
                words.contains("`loft yard task` would act for another agent"),
                "{words}"
            );
            assert!(words.contains("GitHub Copilot"), "{words}");
            // As itself, or as an agent of another session, it is no such call.
            let own = client.begins(&yard, "s2", &format!("own-{at}"), Tool::Runs(&line("")));
            all(&yard, &[own]);
        }
        let other = format!("loft yard read --host {HOST} --session=s3 --agent w1");
        all(
            &yard,
            &[client.begins(&yard, "s2", "other", Tool::Runs(&other))],
        );
    }
}

#[test]
fn a_refusal_stands_where_nothing_of_the_session_can_be_kept_or_read() {
    for client in CLIENTS {
        let yard = staged("enforce");
        all(
            &yard,
            &[client.begins(&yard, "s2", "one", Tool::Writes(SPEC))],
        );
        let state = state_path(&yard, HOST, "s2");
        let before = fs::read(&state).unwrap();
        // A directory in its lock's place: the state can be read, and never locked or written.
        let lock = state.with_extension("lock");
        fs::remove_file(&lock).unwrap();
        fs::create_dir(&lock).unwrap();
        for (call, tool) in [("two", COMMIT), ("three", Tool::Writes(CODE))] {
            refusal(&reply(&yard, &client.begins(&yard, "s2", call, tool)));
        }
        assert_eq!(fs::read(&state).unwrap(), before);
        // State that reads as none is left to the next prompt, which repairs it.
        fs::remove_dir(&lock).unwrap();
        fs::write(&state, "{broken").unwrap();
        let commit = client.begins(&yard, "s2", "four", COMMIT);
        refusal(&reply(&yard, &commit));
        assert_eq!(fs::read_to_string(&state).unwrap(), "{broken");
        all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
        assert_eq!(told(&waiting(&yard)), ["turn.start"]);
        let sessions = state.parent().unwrap().parent().unwrap();
        fs::remove_dir_all(sessions).unwrap();
        fs::write(sessions, "no directory").unwrap();
        refusal(&reply(&yard, &commit));
    }
}

#[test]
fn a_page_server_that_never_answers_holds_back_no_refusal_for_long() {
    for client in CLIENTS {
        let yard = staged("enforce");
        let _silent = silent_server(&yard);
        let began = Instant::now();
        refusal(&reply(&yard, &client.begins(&yard, "s2", "one", COMMIT)));
        assert!(began.elapsed() < Duration::from_secs(4), "{client:?}");
        // What it was never told waits, in flight.
        let whole = ["tool.start one", "guard", "tool.end one"];
        assert_eq!(told(&waiting(&yard)).len(), whole.len());
    }
}

#[test]
fn a_start_heard_or_not_leaves_the_same_judgment() {
    for client in CLIENTS {
        let yard = staged("enforce");
        let commit = |session| client.begins(&yard, session, "one", COMMIT);
        context(&yard, &start(&yard, "s3"));
        let heard = refusal(&reply(&yard, &commit("s3")));
        let missed = refusal(&reply(&yard, &commit("s4")));
        assert_eq!(heard, missed, "{client:?}");
    }
}

#[test]
fn a_main_agent_cannot_mark_a_read_for_another_agent_of_its_session() {
    for (client, level) in LEVELS {
        let mut yard = open();
        yard.git = yard.git.with_config("loft.guards", level);
        let read = format!("loft yard read --host {HOST} --session=s2");
        let another = "--agent w1 --agent-type worker";
        let begins = |call, line: &str| client.begins(&yard, "s2", call, Tool::Runs(line));
        for line in [
            format!("{read} --mark-read {another}"),
            format!("{read} {another} --context --mark-read --format json"),
            format!("HOW='--mark-read {another}'; {read} $HOW"),
        ] {
            let words = refusal(&reply(&yard, &begins("marks", &line)));
            assert!(words.contains("`loft yard read` would act for"), "{words}");
        }
        // To read as another agent changes nothing, and to mark its own read is the agent's to do.
        for (call, line) in [
            ("reads", format!("{read} {another}")),
            ("own", format!("{read} --mark-read")),
        ] {
            all(&yard, &[begins(call, &line)]);
        }
    }
}

#[test]
fn sessions_whose_ids_differ_only_in_capitals_share_no_refusal_and_no_waiting_event() {
    let mut yard = staged("enforce");
    let client = CLIENTS[0];
    let commit = |yard: &Yard, session| client.begins(yard, session, "one", COMMIT);
    let edit = client.begins(&yard, "s2", "two", Tool::Writes(SPEC));
    refusal(&reply(&yard, &commit(&yard, "s2")));
    all(&yard, &[edit]);
    let own = waiting(&yard);
    // The commands of the session whose edit waits are held by it, and the other's are not.
    let next = r#"[{"id": "next", "kind": "stage", "title": "Next", "status": "active"}]"#;
    let write = |session| yard.write(session, next, &["--host", HOST]);
    assert_eq!(write("s2")["errors"][0]["kind"], "guard");
    assert_eq!(write("S2")["outcome"], "written");
    yard.git = on_head("feat/clean");
    assert_eq!(reply(&yard, &commit(&yard, "S2")), json!({}));
    refusal(&reply(&yard, &commit(&yard, "s2")));
    assert_eq!(waiting(&yard), own);
}

#[test]
fn a_long_turn_keeps_every_refusal_and_every_call_that_ended() {
    let mut yard = staged("enforce");
    let client = CLIENTS[0];
    let list = Tool::Runs("ls");
    let first = client.begins(&yard, "s2", "first", COMMIT);
    let ended = [
        client.begins(&yard, "s2", "ended", list),
        client.ran(&yard, "s2", ("ended", list), &json!({})),
    ];
    refusal(&reply(&yard, &first));
    all(&yard, &ended);
    // As many more calls as a session of a host that gives an id again keeps in all.
    let mut kept = state(&yard, HOST, "s2");
    let more = (0..64).map(|at| json!({"call": format!("call-{at}"), "refused": true}));
    kept["over"].as_array_mut().unwrap().extend(more);
    fs::write(state_path(&yard, HOST, "s2"), kept.to_string()).unwrap();
    refusal(&reply(&yard, &client.begins(&yard, "s2", "last", COMMIT)));
    let events = waiting(&yard);
    yard.git = on_head("feat/clean");
    refusal(&reply(&yard, &first));
    all(&yard, &ended);
    assert_eq!(waiting(&yard), events);
}
