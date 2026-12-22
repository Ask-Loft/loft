//! What a recorded start proves of a caller of the Agents Window: that very id, by its own start in the
//! foreground, whatever other spelling of the id leads to its file; and what of an earlier session's
//! such a caller may go on with.

use std::fs;

use serde_json::{Value, json};

use super::super::activity::all;
use super::super::native::{Client, Tool};
use super::super::{
    CODE, WINDOW, begun, context, kept, open, queued, reply, state, state_path, told, window,
};
use super::recorded::{assert_refused, assert_refused_with, command, taken, working};
use crate::common::yard::{ASK, Yard, block, document};
use crate::common::{Scratch, stderr};

const CLIENT: Client = Client::Window;

/// Makes `alias` lead to what is kept of `session`, as a file system that takes the two names for one
/// does by itself.
fn alias(yard: &Yard, session: &str, alias: &str) {
    let [from, to] = [session, alias].map(|id| state_path(yard, WINDOW, id));
    if !to.exists() {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(from, to).unwrap();
    }
}

#[test]
fn another_spelling_of_a_started_id_that_leads_to_its_state_is_no_caller_and_ends_nothing() {
    let yard = working();
    reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
    let own = state(&yard, WINDOW, "s2");
    for id in ["S2", "s2.", "s2.."] {
        alias(&yard, "s2", id);
        let before = kept(&yard);
        assert!(!taken(&yard, id), "{id}");
        // Its hooks are no hooks of the session either, whose events and mark stay as they are.
        all(
            &yard,
            &[
                CLIENT.prompt(&yard, id, "turn-two"),
                CLIENT.begins(&yard, id, "one", Tool::Reads(CODE)),
                CLIENT.stop(&yard, id, "turn-one"),
                CLIENT.session_end(&yard, id),
            ],
        );
        assert_eq!(kept(&yard), before, "{id}");
        // Nor does its start take the session's place where the two names lead to one file.
        let told = context(&yard, &window(&yard, id));
        assert!(told.contains("`loft yard` can refuse its caller"), "{told}");
        assert!(!taken(&yard, id), "{id}");
        assert!(taken(&yard, "s2"), "{id}");
        assert_eq!(state(&yard, WINDOW, "s2"), own, "{id}");
    }
}

#[test]
fn a_recorded_directory_that_is_not_absolute_makes_no_caller_and_one_that_is_gone_still_does() {
    let yard = begun(CLIENT);
    let path = state_path(&yard, WINDOW, "s2");
    let whole = state(&yard, WINDOW, "s2");
    let placed = |dir: &str| {
        let mut state = whole.clone();
        state["dir"] = json!(dir);
        fs::write(&path, state.to_string()).unwrap();
    };
    for dir in ["", ".", "relative", "../up"] {
        placed(dir);
        assert!(!taken(&yard, "s2"), "{dir:?}");
    }
    // The start's own directory may be gone by the time the agent works in another worktree.
    let gone = yard.scratch.0.canonicalize().unwrap().join("gone");
    placed(gone.to_str().unwrap());
    let there = Scratch::with_reading_list();
    let tree = there.0.canonicalize().unwrap().display().to_string();
    let read = yard.read("s2", &["--host", WINDOW, "--tree", &tree]);
    assert_eq!(read["tree"], json!(tree), "{read}");
}

/// Leaves what is kept of `session` as an earlier `loft` left it, which recorded a directory alone.
fn legacy(yard: &Yard, session: &str) {
    let path = state_path(yard, WINDOW, session);
    let mut state = state(yard, WINDOW, session);
    state.as_object_mut().unwrap().remove("foreground");
    fs::write(&path, state.to_string()).unwrap();
    let _ = fs::remove_file(path.with_file_name("revoked"));
}

#[test]
fn a_session_an_earlier_loft_recorded_is_no_caller_until_it_starts_again_and_keeps_its_events() {
    // One that ended, whose end that `loft` did not record, and one that did not.
    for ends in [true, false] {
        let yard = working();
        reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
        if ends {
            reply(&yard, &CLIENT.session_end(&yard, "s2"));
        }
        legacy(&yard, "s2");
        assert!(!taken(&yard, "s2"), "ended: {ends}");
        let waits = queued(&yard, WINDOW, "s2");
        assert_eq!(told(&waits)[0], "turn.start");
        context(&yard, &window(&yard, "s2"));
        assert!(taken(&yard, "s2"), "ended: {ends}");
        assert_eq!(queued(&yard, WINDOW, "s2"), waits);
    }
}

/// Runs `loft yard continue` for `session` from `from`, and gives whether it was recorded; one that was
/// not is refused in its own words, and changes nothing.
pub(super) fn continues(yard: &Yard, session: &str, from: &str) -> bool {
    let before = kept(yard);
    let output = command(yard, &["continue", "--from", from], WINDOW, session);
    let said = document("continue", &output);
    if output.status.success() {
        return said["outcome"] == "recorded";
    }
    let words = ["`--from`", "ended", "Do not try another ID"];
    assert_refused_with(&["continue"], &output, &words);
    assert_eq!(kept(yard), before, "{from}");
    false
}

#[test]
fn a_caller_continues_only_a_conversation_whose_start_and_end_were_recorded() {
    let yard = working();
    let stage = yard.read("s1", &[])["stages"][0]["key"].clone();
    for session in ["runs", "background", "unclear", "s3", "old"] {
        context(&yard, &window(&yard, session));
    }
    let mut background = window(&yard, "background");
    background["is_background_agent"] = json!(true);
    reply(&yard, &background);
    // The conversation is a background agent's as it ends too.
    let mut end = CLIENT.session_end(&yard, "background");
    end["is_background_agent"] = json!(true);
    reply(&yard, &end);
    let mut unclear = CLIENT.session_end(&yard, "unclear");
    unclear["is_background_agent"] = json!(true);
    reply(&yard, &unclear);
    reply(&yard, &CLIENT.session_end(&yard, "old"));
    legacy(&yard, "old");
    // The same id in the other client, whose conversation there ended.
    reply(&yard, &Client::Terminal.start(&yard, "terminal"));
    reply(&yard, &Client::Terminal.session_end(&yard, "terminal"));
    for from in [
        "fake-stage",
        stage.as_str().unwrap(),
        "../s2",
        "",
        "s3",
        "s2",
        "runs",
        "background",
        "unclear",
        "old",
        "terminal",
    ] {
        assert!(!continues(&yard, "s3", from), "{from}");
    }
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    alias(&yard, "s2", "S2");
    assert!(!continues(&yard, "s3", "S2"), "another spelling");
    assert!(continues(&yard, "s3", "s2"));
    // It goes on as the session that ended: its stage and its task are the caller's.
    let read = yard.read("s3", &["--host", WINDOW, "--context"]);
    assert_eq!(read["context"]["stage"]["id"], "own", "{read}");
    // And another may continue it in turn, once it has ended.
    context(&yard, &window(&yard, "s4"));
    assert!(!continues(&yard, "s4", "s3"));
    reply(&yard, &CLIENT.session_end(&yard, "s3"));
    assert!(continues(&yard, "s4", "s3"));
    let read = yard.read("s4", &["--host", WINDOW, "--context"]);
    assert_eq!(read["context"]["stage"]["id"], "own", "{read}");
    // The session it continues may start again, which takes nothing from the record.
    context(&yard, &window(&yard, "s2"));
    assert!(taken(&yard, "s4"));
}

#[test]
fn a_continuation_an_earlier_loft_recorded_of_an_id_no_start_gave_makes_no_caller() {
    let yard = open();
    let home = yard.scratch.home().join(".yard");
    let links = home.join("continuations.json");
    let link = |of: Value| fs::write(&links, of.to_string()).unwrap();
    for session in ["s2", "s3"] {
        context(&yard, &window(&yard, session));
    }
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    for links in [
        json!({"grok-build~s3": "fake-stage"}),
        json!({"grok-build~s3": "s2", "grok-build~s2": "fake-stage"}),
    ] {
        link(links.clone());
        let before = kept(&yard);
        let args = ["read", "--mark-read"];
        let output = command(&yard, &args, WINDOW, "s3");
        let words = ["continues", "new conversation in the Agents Window"];
        assert_refused_with(&args, &output, &words);
        assert_eq!(kept(&yard), before, "{links}");
        // Nor is it passed on to the session that would continue this one.
        reply(&yard, &CLIENT.session_end(&yard, "s3"));
        context(&yard, &window(&yard, "s4"));
        assert!(!continues(&yard, "s4", "s3"), "{links}");
        link(json!({}));
        context(&yard, &window(&yard, "s3"));
        assert!(taken(&yard, "s3"));
        // Another host's session of the same name is another's.
        link(json!({"s3": "fake-stage", "codex~s3": "fake-stage"}));
        assert!(taken(&yard, "s3"));
    }
    // A caller that was refused by its record alone still names no other.
    link(json!({"grok-build~s3": "fake-stage"}));
    let args = ["write"];
    assert_eq!(command(&yard, &args, WINDOW, "s3").status.code(), Some(1));
    assert_refused(&args, &command(&yard, &args, WINDOW, "fake-stage"));
}

#[test]
fn other_hosts_continue_any_session_they_name_as_before() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    for host in ["claude-code", "codex", "grok-build-tui", "other-agent"] {
        let output = command(&yard, &["continue", "--from", "s1"], host, "s2");
        assert!(output.status.success(), "{host}: {}", stderr(&output));
    }
    let read = yard.read("s2", &["--context"]);
    assert_eq!(read["context"]["stage"]["id"], "shape", "{read}");
    assert_eq!(block(&read, "q1")["id"], "q1");
}
