//! What `session.py` runs for the GitHub Copilot app, tried with stand-ins: the SDK in the app, over the
//! CLI the test names, and the versions of all three.

use std::fs;

use serde_json::{Value, json};

use super::client::python_dir;
use crate::common::yard::github_copilot::stand_in;
use crate::common::yard::grok_build::python;
use crate::common::{Scratch, stderr};

/// Runs a session of the app in `home`, whose `node` writes down what it is given, and prints the
/// versions `session.py` read.
const RUNS: &str = r#"
import json, os, sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import session
home = Path(sys.argv[2])
# The stand-ins need no sandbox, and a test may itself run in one.
session.sandboxed = lambda program, held: [program]
os.environ["PATH"] = f"{home}/bin:{os.environ['PATH']}"
plan = {"binary": str(home / "copilot"), "prompt": "Go on", "calls": [["bash", {"command": "ls"}]],
        "application": {"kind": "desktop", "path": str(home / "The app.app")}}
client = session.Client(plan, dict(os.environ), home)
versions = client.versions()
client.session("http://127.0.0.1:9/v1")
json.dump(versions, sys.stdout)
"#;

#[test]
fn the_app_s_own_sdk_is_run_over_the_cli_that_is_named_and_each_tells_its_version() {
    let scratch = Scratch::empty();
    let home = scratch.home();
    let contents = home.join("The app.app/Contents");
    let sdk = contents.join("Resources/copilot-sdk");
    fs::create_dir_all(&sdk).unwrap();
    let list = r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
        <key>CFBundleShortVersionString</key><string>1.2.3</string></dict></plist>"#;
    fs::write(contents.join("Info.plist"), list).unwrap();
    // Another version stands beside the one of the CLI.
    let declared = "export declare const OLD_COPILOT_CLI_VERSION = \"1.1.1\";\n\
        export declare const COPILOT_CLI_VERSION = \"4.5.6-7\";\n";
    fs::write(sdk.join("cliVersion.d.ts"), declared).unwrap();
    stand_in(
        &home.join("copilot"),
        "echo 'GitHub Copilot CLI 4.5.6-7.'; echo 'Run it again.'",
    );
    let given = r#"printf '%s\n' "$1" "$CONTRACT_SDK" "$CONTRACT_RUNTIME" "$CONTRACT_MODEL" \
        "$CONTRACT_PROMPT" "$CONTRACT_CALLS" > "$HOME/given""#;
    stand_in(&home.join("bin/node"), given);
    let output = python(&home)
        .args(["-c", RUNS])
        .arg(python_dir())
        .arg(&home)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let versions: Value = serde_json::from_slice(&output.stdout).unwrap();
    // What the CLI said is told as it said it, for the tests to judge.
    let said = "GitHub Copilot CLI 4.5.6-7.\nRun it again.\n";
    let whole = json!({"cli": said, "application": "1.2.3", "runtime": "4.5.6-7"});
    assert_eq!(versions, whole);
    let given = fs::read_to_string(home.join("given")).unwrap();
    let runner = python_dir().join("runtime.mjs").canonicalize().unwrap();
    let resources = contents.join("Resources").display().to_string();
    let whole = [
        &runner.display().to_string(),
        &resources,
        &home.join("copilot").display().to_string(),
        "http://127.0.0.1:9/v1",
        "Go on",
        r#"[["bash", {"command": "ls"}]]"#,
    ];
    assert_eq!(given.lines().collect::<Vec<_>>(), whole);
}
