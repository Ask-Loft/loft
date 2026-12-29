//! What `session.py` keeps of the hooks, tried without a client: the hook of a session's end can begin
//! once the client is gone, so the runs are taken only after it, and once none came for a while.

use serde_json::{Value, json};

use super::client::python_dir;
use crate::common::yard::grok_build::python;
use crate::common::{Scratch, stderr};

/// Runs a hook for each event of `begins`, that many seconds late and each half a second long, and gives
/// the events `session.py` kept with `quiet` and `patience` for its own. The time is simulated: it moves on
/// only as `session.py` sleeps, and stands still however long the machine takes to begin or to end a hook.
const RUNS: &str = r#"
import json, os, sched, subprocess, sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import session
home = Path(sys.argv[2])
begins, session.QUIET, session.PATIENCE = json.loads(sys.argv[3])
records = home / "records"
records.mkdir()
# Takes its input, says that it runs for as long as it is heard, and then replies.
slow = home / "slow"
slow.write_text('#!/bin/sh\ncat > /dev/null\nyes >&"$SAYS"\necho "{}"\n')
slow.chmod(0o755)
session.recorder(home / "loft", slow, records)
# Begins far from 0 and sleeps a little longer than asked, as the machine's time does.
class Time:
    now = began = 1000
    def monotonic(self):
        return self.now
    def sleep(self, seconds):
        assert self.now <= self.began + session.PATIENCE, "the session is not given up"
        self.now += seconds + 0.001
        hooks.run(blocking=False)
session.time = Time()
hooks = sched.scheduler(session.time.monotonic)
def begin(event, ends):
    heard, says = os.pipe()
    hook = subprocess.Popen(
        [home / "loft", "yard", "hook"], env=dict(os.environ, SAYS=str(says)),
        pass_fds=[says], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
    os.close(says)
    hook.stdin.write(json.dumps({"hook_event_name": event}))
    hook.stdin.close()
    said = os.read(heard, 1)
    assert said, "a hook ended before it ran its program"
    hooks.enterabs(ends, 0, end, (hook, heard))
def end(hook, heard):
    os.close(heard)
    hook.wait()
for event, late in begins:
    at = session.time.began + late
    hooks.enterabs(at, 0, begin, (event, at + 0.5))
kept = session.recorded(records)
print(json.dumps(sorted(run["hook"]["hook_event_name"] for run in kept)))
"#;

fn kept(begins: &Value, quiet: f64, patience: f64) -> Value {
    let scratch = Scratch::empty();
    let output = python(&scratch.home())
        .args(["-c", RUNS])
        .arg(python_dir())
        .arg(scratch.home())
        .arg(json!([begins, quiet, patience]).to_string())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn the_hook_of_a_session_s_end_is_waited_for_however_long_nothing_else_came() {
    let begins = json!([["SessionStart", 0], ["SessionEnd", 1.5]]);
    assert_eq!(
        kept(&begins, 0.4, 10.0),
        json!(["SessionEnd", "SessionStart"])
    );
}

#[test]
fn a_hook_that_begins_once_the_end_s_is_over_is_kept_too() {
    let begins = json!([["SessionEnd", 0], ["SessionEnd", 0.9]]);
    assert_eq!(
        kept(&begins, 2.0, 10.0),
        json!(["SessionEnd", "SessionEnd"])
    );
}

#[test]
fn a_session_that_shows_no_end_is_given_up_and_what_ran_is_kept() {
    assert_eq!(kept(&json!([["Stop", 0]]), 0.4, 2.0), json!(["Stop"]));
    assert_eq!(kept(&json!([]), 0.4, 1.0), json!([]));
}
