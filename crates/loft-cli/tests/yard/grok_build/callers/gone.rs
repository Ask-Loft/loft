//! The end of a turn or of a session of the Terminal UI whose workspace or directory is gone: it
//! settles what the session's start or last prompt recorded, as it would with the directory there,
//! and admits nothing that such an end would not.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::activity::log;
use super::super::native::{Client, INTERRUPTED, Tool, merged};
use super::super::{
    CODE, TERMINAL, kept, open, queued, refused, reply, state, state_path, told, with,
};
use super::lifetime::step;
use super::recorded::works;
use crate::common::Scratch;
use crate::common::served::Served;
use crate::common::yard::{Yard, block, document};
use crate::yard::agents::on_request::on_request;

const CLIENT: Client = Client::Terminal;

/// The events the client tells of an end with, and whether each ends the agent's work.
const ENDS: [(&str, bool); 4] = [
    ("stop", false),
    ("stop_failure", false),
    (INTERRUPTED, true),
    ("session_end", true),
];

/// What becomes of the session's directories before it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lost {
    Nothing,
    /// The directory it works in, below a workspace that stays.
    Directory,
    /// The whole workspace, renamed.
    Workspace,
}

/// A session of the Terminal UI in a workspace of its own, beside `yard`, whose Yard Log lies in
/// another worktree.
struct Session {
    yard: Yard,
    workspace: PathBuf,
    /// Holds the workspace.
    _around: Scratch,
}

impl Session {
    /// The session `s2`, started and at its first turn in `yard`, with an active task there.
    fn at_work(yard: Yard) -> Self {
        let session = Self::placed(yard);
        session.run(CLIENT.start(&session.yard, "s2"));
        session.run(CLIENT.prompt(&session.yard, "s2", "turn-one"));
        works(&session.yard, CLIENT, &["--tree", "."]);
        session
    }

    /// No session yet, in `yard` and the workspace.
    fn placed(yard: Yard) -> Self {
        let around = Scratch::empty();
        let workspace = around.0.canonicalize().unwrap().join("repository");
        fs::create_dir_all(workspace.join("src/deep")).unwrap();
        fs::write(workspace.join("loft.lock.json"), "{}").unwrap();
        Self {
            yard,
            workspace,
            _around: around,
        }
    }

    fn cwd(&self) -> PathBuf {
        self.workspace.join("src/deep")
    }

    /// `hook`, told from `cwd` in `workspace`.
    fn from(hook: Value, cwd: &Path, workspace: &Path) -> Value {
        merged(hook, &json!({ "cwd": cwd, "workspaceRoot": workspace }))
    }

    /// `hook`, told from where the session works.
    fn here(&self, hook: Value) -> Value {
        Self::from(hook, &self.cwd(), &self.workspace)
    }

    fn run(&self, hook: Value) {
        assert_eq!(reply(&self.yard, &self.here(hook)), json!({}));
    }

    /// The end of the turn `turn-one` or of the session that the client calls `event`.
    fn end(&self, event: &str) -> Value {
        let yard = &self.yard;
        self.here(match event {
            "session_end" => CLIENT.session_end(yard, "s2"),
            INTERRUPTED => CLIENT.interrupted(yard, "s2", "turn-one"),
            "stop" => CLIENT.stop(yard, "s2", "turn-one"),
            _ => merged(
                CLIENT.stop(yard, "s2", "turn-one"),
                &json!({"hookEventName": event, "hook_event_name": "StopFailure"}),
            ),
        })
    }

    fn lose(&self, lost: Lost) {
        match lost {
            Lost::Nothing => {}
            Lost::Directory => fs::remove_dir(self.cwd()).unwrap(),
            Lost::Workspace => {
                fs::rename(&self.workspace, self.workspace.with_file_name("renamed")).unwrap();
            }
        }
    }

    fn queued(&self) -> Vec<Value> {
        queued(&self.yard, TERMINAL, "s2")
    }
}

/// The events told of the one turn of a session.
const TURN: [&str; 2] = ["turn.start", "turn.end"];

/// Tells `end` to `session`, and asserts that its turn is closed once, where the session works.
fn settles(session: &Session, end: &Value) {
    assert_eq!(reply(&session.yard, end), json!({}), "{end}");
    let events = session.queued();
    assert_eq!(told(&events), TURN, "{end}");
    let own = |event: &Value| event["dir"] == json!(session.cwd()) && event["turn"] == "turn-one";
    assert!(events.iter().all(own), "{end}: {events:?}");
}

#[test]
fn each_end_settles_the_session_as_it_would_with_its_directory_there() {
    for (event, ends_work) in ENDS {
        for lost in [Lost::Nothing, Lost::Directory, Lost::Workspace] {
            let session = Session::at_work(open());
            let end = session.end(event);
            session.lose(lost);
            assert_eq!(step(&session.yard), "active");
            let left = if ends_work { "open" } else { "active" };
            settles(&session, &end);
            assert_eq!(step(&session.yard), left, "{event} {lost:?}");
            // Told again, it closes the turn no second time.
            settles(&session, &end);
            assert_eq!(step(&session.yard), left, "{event} {lost:?}");
        }
    }
}

#[test]
fn a_session_end_after_the_end_of_its_turn_returns_its_task_and_closes_no_turn_again() {
    for lost in [Lost::Nothing, Lost::Directory, Lost::Workspace] {
        let session = Session::at_work(open());
        let ends = ENDS.map(|(event, _)| session.end(event));
        session.lose(lost);
        for end in &ends {
            reply(&session.yard, end);
        }
        assert_eq!(told(&session.queued()), TURN, "{lost:?}");
        assert_eq!(step(&session.yard), "open", "{lost:?}");
    }
}

#[test]
fn a_session_end_returns_the_session_s_tasks_in_every_worktree_it_worked_in_that_is_still_there() {
    for lost in [Lost::Nothing, Lost::Workspace] {
        let session = Session::at_work(open());
        let yard = &session.yard;
        let elsewhere = [Scratch::with_reading_list(), Scratch::with_reading_list()];
        let trees = elsewhere
            .each_ref()
            .map(|there| there.0.canonicalize().unwrap().display().to_string());
        for tree in &trees {
            works(yard, CLIENT, &["--tree", tree]);
        }
        // A task of another session there is none of its.
        let other = json!([{"id": "theirs", "kind": "task", "stage": "own", "title": "Theirs",
            "state": "active", "assignee": {"host": TERMINAL, "session": "s3"}}]);
        yard.write(
            "s3",
            &other.to_string(),
            &["--host", TERMINAL, "--tree", &trees[0]],
        );
        let [first, gone] = elsewhere;
        fs::remove_dir_all(&gone.0).unwrap();
        let end = session.end("session_end");
        session.lose(lost);
        assert_eq!(reply(yard, &end), json!({}));
        assert_eq!(step(yard), "open", "{lost:?}");
        let read = yard.read("s1", &["--tree", &trees[0]]);
        let state = |id| block(&read, id)["version"]["body"]["state"].clone();
        assert_eq!(state("step"), "open", "{lost:?}");
        assert_eq!(state("theirs"), "active", "{lost:?}");
        assert!(!gone.0.exists());
        drop(first);
    }
}

#[test]
fn what_a_session_whose_workspace_is_gone_left_reaches_the_page_server_once() {
    let session = Session::at_work(open());
    let yard = &session.yard;
    let waiting = state(yard, TERMINAL, "s2");
    let ends = [session.end("stop_failure"), session.end("session_end")];
    session.lose(Lost::Workspace);
    fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
    let _served = Served::start(yard, &[]);
    reply(yard, &ends[0]);
    assert_eq!(told(&log(yard, CLIENT)), TURN);
    // The page server kept a batch whose answer the hook never saw, which the next sends again.
    let mut lost = state(yard, TERMINAL, "s2");
    assert_eq!(lost["in_flight"], json!([]));
    lost["in_flight"] = waiting["events"].clone();
    fs::write(state_path(yard, TERMINAL, "s2"), lost.to_string()).unwrap();
    reply(yard, &ends[1]);
    assert_eq!(told(&log(yard, CLIENT)), TURN);
    assert_eq!(session.queued(), Vec::<Value>::new());
    assert_eq!(step(yard), "open");
}

#[test]
fn a_directory_that_is_gone_is_refused_where_it_is_relative_or_lay_outside_the_workspace() {
    let session = Session::at_work(open());
    let ends = ENDS.map(|(event, _)| session.end(event));
    session.lose(Lost::Workspace);
    let (cwd, workspace) = (session.cwd(), session.workspace.clone());
    let beside = workspace.with_file_name("elsewhere");
    let alike = workspace.with_file_name("repository-other");
    // One that is still there leads out of the workspace by a link.
    let left = workspace.with_file_name("left");
    fs::create_dir(&left).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&beside, left.join("out")).unwrap();
    let before = kept(&session.yard);
    let wrong = [
        (
            Path::new("repository/src/deep").to_owned(),
            workspace.clone(),
        ),
        (cwd.clone(), Path::new("repository").to_owned()),
        (PathBuf::new(), workspace.clone()),
        (cwd.clone(), PathBuf::new()),
        (beside, workspace.clone()),
        (alike, workspace.clone()),
        (workspace.clone(), cwd.clone()),
        (workspace.join("src/../../elsewhere"), workspace.clone()),
        (cwd.join("../.."), workspace),
        #[cfg(unix)]
        (left.join("out"), left.clone()),
        #[cfg(unix)]
        (left.join("out/deep"), left),
    ];
    for end in &ends {
        for (cwd, workspace) in &wrong {
            refused(&session.yard, &Session::from(end.clone(), cwd, workspace));
        }
        for field in ["cwd", "workspaceRoot"] {
            for value in [None, Some(json!(null)), Some(json!([cwd]))] {
                refused(&session.yard, &with(end.clone(), &[(field, value)]));
            }
        }
    }
    assert_eq!(kept(&session.yard), before);
    // What lay in it settles the session all the same.
    reply(&session.yard, &ends[3]);
    assert_eq!(step(&session.yard), "open");
}

#[test]
fn a_directory_that_is_gone_makes_no_main_agent_of_a_subagent_or_of_a_session_never_heard() {
    let session = Session::at_work(open());
    let ends = ENDS.map(|(event, _)| session.end(event));
    session.lose(Lost::Workspace);
    let before = kept(&session.yard);
    for end in &ends {
        for other in [
            json!({"subagentType": "explore"}),
            json!({"subagentId": "child"}),
            json!({"parentSessionId": "s2"}),
            json!({"sessionId": "s3", "session_id": "s3"}),
        ] {
            let hook = merged(end.clone(), &other);
            assert_eq!(reply(&session.yard, &hook), json!({}), "{hook}");
            assert_eq!(kept(&session.yard), before, "{hook}");
        }
        let two = merged(end.clone(), &json!({"session_id": "s3"}));
        refused(&session.yard, &two);
    }
    assert_eq!(kept(&session.yard), before);
}

#[test]
fn any_other_hook_whose_workspace_is_gone_is_refused() {
    let session = Session::at_work(open());
    let yard = &session.yard;
    let others = [
        CLIENT.start(yard, "s2"),
        CLIENT.prompt(yard, "s2", "turn-two"),
        CLIENT.begins(yard, "s2", "one", Tool::Reads(CODE)),
        CLIENT.ends(yard, "s2", "one", Tool::Reads(CODE), false),
    ];
    let others = others.map(|hook| session.here(hook));
    session.lose(Lost::Workspace);
    let before = kept(yard);
    for hook in &others {
        refused(yard, hook);
    }
    assert_eq!(kept(yard), before);
}

#[test]
fn a_session_in_which_yard_client_waited_leaves_nothing_as_its_directory_goes() {
    for asks in [false, true] {
        let session = Session::placed(on_request(open()));
        let yard = &session.yard;
        session.run(CLIENT.start(yard, "s2"));
        let prompt = CLIENT.prompt(yard, "s2", "turn-one");
        let words = if asks { "Use Yard" } else { "Fix it." };
        session.run(merged(prompt, &json!({ "prompt": words })));
        let ends = ENDS.map(|(event, _)| session.end(event));
        session.lose(Lost::Workspace);
        for end in &ends {
            assert_eq!(reply(yard, end), json!({}));
        }
        let left: &[&str] = if asks {
            &["turn.start", "turn.end"]
        } else {
            &[]
        };
        assert_eq!(told(&session.queued()), left, "asked: {asks}");
        let protocol = document("protocol", &yard.run(&["protocol"]));
        assert_eq!(protocol["workingTree"]["onRequest"], true);
    }
}
