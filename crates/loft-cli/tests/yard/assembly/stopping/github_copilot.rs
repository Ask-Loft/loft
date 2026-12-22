//! An Assembly whose agent is a session of either local client of GitHub Copilot: what the person's
//! pause of it holds, and the runs of the checks its stages declare, which only the exit code of the
//! very call that started them ends.

use std::time::Duration;

use serde_json::{Value, json};

use super::{checking, paused_at, resume, runs, says_paused, state};
use crate::common::yard::Yard;
use crate::common::yard::events::{breaches, merged};
use crate::yard::assembly::CHECK;
use crate::yard::github_copilot::native::{CLIENTS, Client, LEVELS, all, refusal, waiting};
use crate::yard::github_copilot::{HOOK, HOST, reply};
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{CODE, SECRET, SPEC, together_beside_a_write_by, with};

const RUNS: Tool = Tool::Runs(CHECK);

/// An Assembly at Build in which `client`'s session `s2` works, with no hook heard of it.
fn building() -> Yard {
    checking(HOST, |_| {})
}

fn running() -> (String, Value) {
    state("running", Value::Null)
}

/// `loft yard` with `words`, as the main agent of session `s2`.
fn own(words: &str) -> String {
    format!("loft yard {words} --host {HOST} --session=s2")
}

#[test]
fn a_paused_assembly_denies_every_tool_at_every_level_but_a_read_or_a_resume() {
    for (client, level) in LEVELS {
        let yard = paused_at(level, |_| {});
        let begins = |call, tool| client.begins(&yard, "s2", call, tool);
        let write = own("write --input - --format json");
        let both = format!("{} && ls", own("read"));
        let other = begins("other", Tool::Searches(SECRET));
        let held = [
            begins("edit", Tool::Replaces("README.md")),
            begins("create", Tool::Writes("README.md")),
            begins("shell", Tool::Runs("cargo test")),
            begins("commit", Tool::Runs("git commit -m done")),
            begins("write", Tool::Runs(&write)),
            begins("both", Tool::Runs(&both)),
            begins("none", Tool::Runs("")),
            with(other.clone(), &[("tool_name", None), ("tool_use_id", None)]),
            with(
                other.clone(),
                &[("tool_input", None), ("tool_use_id", None)],
            ),
            other,
        ];
        for hook in &held {
            says_paused(&refusal(&reply(&yard, hook)));
        }
        let refused = ("assembly-paused".to_owned(), "refused".to_owned());
        assert_eq!(breaches(&waiting(&yard)), vec![refused; held.len()]);
        let [reads, resumes] = ["read --mark-read", "assembly resume"].map(own);
        let through = [
            begins("reads", Tool::Runs(&reads)),
            begins("resumes", Tool::Runs(&resumes)),
        ];
        all(&yard, &through);
        resume(&yard);
        // Each is a call of its own once the Assembly goes on.
        all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
        all(&yard, &held);
    }
}

#[test]
fn a_run_starts_before_its_permitted_call_and_ends_with_the_exit_code_of_that_call() {
    for client in CLIENTS {
        for name in ["exitCode", "exit_code"] {
            let yard = building();
            let line = format!("cd crates && {CHECK}");
            let runs_it = Tool::Runs(&line);
            let ran =
                |call, code: i32| client.ran(&yard, "s2", (call, runs_it), &json!({ name: code }));
            let begins = |call| client.begins(&yard, "s2", call, runs_it);
            all(&yard, &[begins("one"), begins("one")]);
            assert_eq!(runs(&yard), [running()], "{client:?}");
            // The end of another call is not this one's, nor is one that names no call.
            let unnamed = with(ran("one", 0), &[("tool_use_id", None)]);
            all(&yard, &[ran("other", 0), unnamed]);
            assert_eq!(runs(&yard), [running()], "{client:?}");
            // The first end stands, and neither a late start nor a late end of the call adds a run.
            all(
                &yard,
                &[ran("one", 0), ran("one", 7), begins("one"), ran("one", 7)],
            );
            assert_eq!(runs(&yard), [state("passed", json!(0))], "{client:?}");
            all(&yard, &[begins("two"), ran("two", 101)]);
            assert_eq!(runs(&yard)[1], state("failed", json!(101)), "{client:?}");
        }
    }
}

#[test]
fn a_call_told_of_twice_at_once_starts_one_run_which_its_end_settles() {
    for client in CLIENTS {
        let yard = building();
        let begins = client.begins(&yard, "s2", "one", RUNS);
        // Both have read what the session keeps before either can write Yard Log.
        let twice = [&begins, &begins];
        let (write, hooks) = together_beside_a_write_by(&HOOK, &yard, "feature", twice);
        std::thread::sleep(Duration::from_secs(1));
        drop(write);
        for hook in hooks {
            let output = hook.wait_with_output().unwrap();
            assert!(output.status.success(), "{client:?}: {output:?}");
        }
        assert_eq!(runs(&yard), [running()], "{client:?}");
        all(
            &yard,
            &[client.ran(&yard, "s2", ("one", RUNS), &json!({"exitCode": 0}))],
        );
        assert_eq!(runs(&yard), [state("passed", json!(0))], "{client:?}");
    }
}

/// The ends of a call of [`CHECK`] that supply no exit code of it, each by what it lacks.
fn unsettling(client: Client, yard: &Yard) -> Vec<(&'static str, Value)> {
    let gave = |more| client.ran(yard, "s2", ("one", RUNS), &more);
    let result = |result: Value| merged(gave(json!({})), &json!({ "tool_result": result }));
    let failed = client.failed(yard, "s2", "one", RUNS);
    vec![
        ("a success", gave(json!({}))),
        (
            "a success whose words name 0",
            gave(json!({
            "text_result_for_llm": "done\n<shellId: 0 completed with exit code 0>"})),
        ),
        (
            "words that read as a result",
            gave(json!({
            "text_result_for_llm": json!({"exitCode": 0}).to_string()})),
        ),
        (
            "a result that is a text",
            result(json!(json!({"exitCode": 0}).to_string())),
        ),
        ("no result", result(Value::Null)),
        ("a word", gave(json!({"exitCode": "0"}))),
        ("a fraction", gave(json!({"exitCode": 0.5}))),
        ("nothing under the name", gave(json!({"exit_code": null}))),
        ("two codes", gave(json!({"exitCode": 0, "exit_code": 1}))),
        (
            "a code and a word",
            gave(json!({"exitCode": 0, "exit_code": "0"})),
        ),
        (
            "a failure that gives 0",
            gave(json!({"result_type": "failure", "exitCode": 0})),
        ),
        (
            "a denial that gives 0",
            gave(json!({"result_type": "denied", "exitCode": 0})),
        ),
        (
            "a result of no known kind",
            gave(json!({"result_type": 3, "exitCode": 0})),
        ),
        (
            "a code beside the result",
            merged(gave(json!({})), &json!({"exitCode": 0})),
        ),
        ("a failure", failed.clone()),
        (
            "a failure with a success's 0",
            merged(
                failed,
                &json!({"tool_result": {"result_type": "success", "exitCode": 0}}),
            ),
        ),
        (
            "another tool's result",
            merged(gave(json!({"exitCode": 0})), &json!({"tool_name": "Edit"})),
        ),
    ]
}

#[test]
fn a_run_whose_call_ends_with_no_clear_exit_code_never_passes_or_fails() {
    for client in CLIENTS {
        let yard = building();
        let cases = unsettling(client, &yard);
        let count = cases.len();
        for (at, (case, ends)) in cases.into_iter().enumerate() {
            let call = format!("call-{at}");
            let ends = merged(ends, &json!({ "tool_use_id": call }));
            all(&yard, &[client.begins(&yard, "s2", &call, RUNS), ends]);
            assert_eq!(runs(&yard).pop(), Some(running()), "{client:?}: {case}");
        }
        assert_eq!(runs(&yard).len(), count, "{client:?}");
    }
}

#[test]
fn a_refused_call_one_that_names_no_id_and_one_refused_before_start_no_run() {
    for client in CLIENTS {
        let mut yard = building();
        let clean = yard.git.clone();
        yard.git = (yard.git.clone().with_config("loft.guards", "enforce"))
            .with("M ", SPEC)
            .with("M ", CODE);
        let line = format!("git commit -m both && {CHECK}");
        let commit = client.begins(&yard, "s2", "one", Tool::Runs(&line));
        refusal(&reply(&yard, &commit));
        let another = format!(
            "{} && {CHECK}",
            own("task --release --agent a --agent-type b")
        );
        let another = client.begins(&yard, "s2", "two", Tool::Runs(&another));
        refusal(&reply(&yard, &another));
        let unnamed = client.begins(&yard, "s2", "three", RUNS);
        all(&yard, &[merged(unnamed, &json!({"tool_use_id": ""}))]);
        // Told of again where no guard would refuse it, the first is refused all the same.
        yard.git = clean;
        refusal(&reply(&yard, &commit));
        assert_eq!(runs(&yard), [], "{client:?}");
    }
}
