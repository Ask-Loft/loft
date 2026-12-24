//! For whom the commands of `loft yard` in a client's shell call act: one that would act for another
//! agent of the session's own is refused, however strictly the repository has the guards act, and
//! before any guard judges the call.

use super::super::guards::breaches;
use super::super::native::{BOTH, Client, Tool};
use super::super::{CODE, COMMIT, SECRET, SPEC, begun, queued, reply, staged, told};

#[test]
fn a_command_that_would_act_for_another_agent_of_the_session_is_refused_at_every_level() {
    for client in BOTH {
        for level in ["enforce", "warn", "record"] {
            let mut yard = begun(client);
            yard.git = yard.git.clone().with_config("loft.guards", level);
            let host = client.host();
            let begins = |call, line: &str| client.begins(&yard, "s2", call, Tool::Runs(line));
            let another = format!("--session=s2 --agent {SECRET} --agent-type {SECRET}");
            let refused = [
                format!("loft yard task work --state active --host {host} {another}"),
                format!("ls; loft yard write --input - --host {host} {another}"),
                format!("WHO='{another}'; loft yard assembly pause --host {host} $WHO"),
                format!("loft yard read --mark-read --host {host} {another}"),
            ];
            for line in &refused {
                let words = client.refusal(&reply(&yard, &begins("one", line)));
                assert!(words.contains("would act for another agent"), "{words}");
                assert!(!words.contains(SECRET), "{words}");
            }
            // It is no breach of a rule, and the call that never ran is not left under way.
            assert_eq!(breaches(&yard, client), [], "{client:?} at {level}");
            let events = queued(&yard, host, "s2");
            assert_eq!(
                told(&events)[..2],
                ["tool.start one", "tool.end one"],
                "{client:?}"
            );
            assert_eq!(events[1]["failed"], true);
            for (call, line) in [
                (
                    "own",
                    format!("loft yard task --release --host {host} --session=s2"),
                ),
                ("reads", format!("loft yard read --host {host} {another}")),
                (
                    "other",
                    format!(
                        "loft yard task --release --host {host} --session=s3 --agent a --agent-type b"
                    ),
                ),
                (
                    "host",
                    format!("loft yard task --release --host codex {another}"),
                ),
                // A command that names no host acts for a session of Claude Code's.
                ("none", format!("loft yard task --release {another}")),
                (
                    "untold",
                    format!("loft yard task --release --host {host} --session=s2 $WHO"),
                ),
            ] {
                assert_eq!(
                    reply(&yard, &begins(call, &line)),
                    client.allowed(),
                    "{line}"
                );
            }
        }
    }
}

#[test]
fn a_refusal_for_whom_a_command_acts_comes_before_the_guards_and_stops_what_they_would_let_through()
{
    for client in BOTH {
        let mut yard = staged(client, "warn");
        let line = format!(
            "{COMMIT} && loft yard task --release --host {} --session=s2 --agent a --agent-type b",
            client.host()
        );
        let both = client.begins(&yard, "s2", "one", Tool::Runs(&line));
        let words = client.refusal(&reply(&yard, &both));
        assert!(words.contains("would act for another agent"), "{words}");
        // The commit of the refused call was never made, so none is looked for after it.
        yard.git = yard.git.clone().committed("c1", &[SPEC, CODE]);
        reply(
            &yard,
            &client.ends(&yard, "s2", "one", Tool::Runs(&line), true),
        );
        assert_eq!(breaches(&yard, client), [], "{client:?}");
    }
}

#[test]
fn a_command_that_takes_its_session_from_the_terminal_ui_s_shell_is_refused_as_one_that_writes_it()
{
    let another = "--agent other --agent-type worker";
    let task = "loft yard task --release --host grok-build-tui";
    let begins = |client: Client, line: &str| {
        let yard = begun(client);
        let said = client.begins(&yard, "s2", "one", Tool::Runs(line));
        reply(&yard, &said)
    };
    for session in [
        r#"--session="${GROK_SESSION_ID:?}""#,
        r#"--session "${GROK_SESSION_ID:?}""#,
        "--session=${GROK_SESSION_ID:?}",
        r#""--session=${GROK_SESSION_ID:?no session}""#,
        r#"--session="$GROK_SESSION_ID""#,
        "--session $GROK_SESSION_ID",
        r#"--session="${GROK_SESSION_ID}""#,
        "--session ${GROK_SESSION_ID?}",
    ] {
        let words = Client::Terminal.refusal(&begins(
            Client::Terminal,
            &format!("{task} {session} {another}"),
        ));
        assert!(words.contains("would act for another agent"), "{words}");
    }
    let own = r#"--session="${GROK_SESSION_ID:?}""#;
    for refused in [
        // What is set for the command alone comes after its shell read the words.
        format!("GROK_SESSION_ID=s3 {task} {own} {another}"),
        format!(r#"S="$GROK_SESSION_ID"; {task} --session="$S" {another}"#),
        format!("export GROK_SESSION_ID=s2 && {task} {own} {another}"),
    ] {
        Client::Terminal.refusal(&begins(Client::Terminal, &refused));
    }
    for allowed in [
        format!("{task} {own}"),
        // The shell puts nothing in these.
        format!("{task} --session='$GROK_SESSION_ID' {another}"),
        format!("{task} --session='${{GROK_SESSION_ID:?}}' {another}"),
        format!(r"{task} --session=\$GROK_SESSION_ID {another}"),
        format!(r#"{task} --session="\${{GROK_SESSION_ID:?}}" {another}"#),
        // Another session's, or one that the words do not tell.
        format!("GROK_SESSION_ID=s3; {task} {own} {another}"),
        format!("export GROK_SESSION_ID=s3 && {task} {own} {another}"),
        format!("GROK_SESSION_ID=$(cat id); {task} {own} {another}"),
        format!("GROK_SESSION_ID=; {task} {own} {another}"),
        format!("unset GROK_SESSION_ID; {task} --session=$GROK_SESSION_ID {another}"),
        format!(r#"{task} --session="$OTHER_SESSION_ID" {another}"#),
        format!(r#"{task} --session="x$GROK_SESSION_ID" {another}"#),
        format!(r#"{task} --session="${{GROK_SESSION_ID#s}}" {another}"#),
    ] {
        let said = begins(Client::Terminal, &allowed);
        assert_eq!(said, Client::Terminal.allowed(), "{allowed}");
    }
    // The Agents Window's shell names no session.
    let line = format!("loft yard task --release --host grok-build {own} {another}");
    assert_eq!(begins(Client::Window, &line), Client::Window.allowed());
}
