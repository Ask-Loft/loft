//! What `session.py` keeps of the hooks, tried without a client: the hook of a session's end can begin
//! once the client is gone, so the runs are taken only after it, and once none came for a while.

use serde_json::{Value, json};

use super::client::python_dir;
use crate::common::yard::grok_build::python;
use crate::common::{Scratch, stderr};

/// Runs a hook for each event of `begins`, that many seconds late and each half a second long, and gives
/// the events `session.py` kept with `quiet` and `patience` for its own.
const RUNS: &str = r##"
import json, signal, subprocess, sys, threading, time
from pathlib import Path
# Ends a wait that `session.py` never gives up, so that the test fails.
signal.alarm(20)
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import session
home = Path(sys.argv[2])
begins, session.QUIET, session.PATIENCE = json.loads(sys.argv[3])
records = home / "records"
records.mkdir()
slow = home / "slow"
slow.write_text("#!/bin/sh\ncat > /dev/null\nsleep 0.5\necho '{}'\n")
slow.chmod(0o755)
session.recorder(home / "loft", slow, records)
def run(event, late):
    time.sleep(late)
    hook = json.dumps({"hook_event_name": event})
    subprocess.run([home / "loft", "yard", "hook"], input=hook, text=True, stdout=subprocess.DEVNULL)
runs = [threading.Thread(target=run, args=each) for each in begins]
for each in runs:
    each.start()
kept = session.recorded(records)
print(json.dumps(sorted(run["hook"]["hook_event_name"] for run in kept)))
for each in runs:
    each.join()
"##;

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
