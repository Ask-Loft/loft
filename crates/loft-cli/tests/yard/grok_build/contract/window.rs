//! The Agents Window's plugin in the installed application, on demand: the application's own loader
//! reads the committed plugin's skills from a scratch home. That the loader lists a hook says
//! nothing of its being run: [`super::executor`] holds what the client runs. Run it with
//!
//! ```sh
//! LOFT_GROK_CONTRACT_APP="/Applications/Grok Build.app" cargo nextest run -p loft-cli \
//!   --run-ignored only -E 'test(/yard::grok_build::contract::window::/)'
//! ```
//!
//! The application is never started.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::super::WINDOW_VERSION;
use super::application;
use crate::common::yard::grok_build::{NAME, WINDOW_PLUGIN, earlier_hooks, three_plugins};
use crate::common::{Scratch, isolate, stderr, workspace};

/// What the application at `LOFT_GROK_CONTRACT_APP` loads from `home`, with the plugins of other
/// tools or without them. Node's permissions keep the application's code from writing a file and
/// from starting a program, and it is given no module that reaches the network.
fn loaded(home: &Path, work: &Path, third_party: bool) -> Value {
    let mut command = Command::new("node");
    isolate(&mut command, home);
    let output = command
        .args(["--permission", "--allow-fs-read=*", "--no-warnings"])
        .arg(workspace().join("crates/loft-cli/tests/yard/grok_build/contract/window.cjs"))
        .args([&application(), home, work])
        .arg(third_party.to_string())
        .env("PATH", std::env::var_os("PATH").unwrap())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        loaded["version"], WINDOW_VERSION,
        "review the contract's pin"
    );
    loaded
}

/// The names of the plugins `loaded` holds.
fn names(loaded: &Value) -> Vec<&str> {
    let plugins = loaded["plugins"].as_array().unwrap().iter();
    plugins
        .map(|plugin| plugin["name"].as_str().unwrap())
        .collect()
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_loads_its_own_plugin_s_skills_without_hooks_and_none_once_it_is_removed()
{
    let scratch = Scratch::empty();
    let home = scratch.home().canonicalize().unwrap();
    let work = scratch.0.canonicalize().unwrap();
    let own = three_plugins(&home);
    // The Claude Code plugin comes too, unless the person leaves other tools' plugins out.
    assert_eq!(names(&loaded(&home, &work, true)), ["loft", NAME]);
    let alone = loaded(&home, &work, false);
    assert_eq!(names(&alone), [NAME]);
    let plugin = &alone["plugins"][0];
    assert_eq!(plugin["source"], "user-local");
    assert_eq!(plugin["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        plugin["skills"],
        json!(["skills/loft-spec/SKILL.md", "skills/yard/SKILL.md"])
    );
    assert_eq!(plugin["hooks"], json!(null), "{plugin}");
    // An earlier copy's hooks are listed, though the client's agent host runs none of them.
    earlier_hooks(&own);
    let earlier = loaded(&home, &work, false);
    let hooks = &earlier["plugins"][0]["hooks"]["config"]["hooks"];
    assert_eq!(hooks.as_object().unwrap().len(), 7, "{earlier}");

    // The client takes a copy, and passes over a link to a checkout elsewhere.
    fs::remove_dir_all(&own).unwrap();
    symlink(workspace().join(WINDOW_PLUGIN), &own).unwrap();
    let linked = loaded(&home, &work, false);
    assert_eq!(names(&linked), [""; 0]);
    let said = linked["said"].to_string();
    assert!(said.contains("rejected: symlink target"), "{said}");
    fs::remove_file(&own).unwrap();
    assert_eq!(names(&loaded(&home, &work, true)), ["loft"]);
}
