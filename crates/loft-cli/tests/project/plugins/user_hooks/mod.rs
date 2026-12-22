//! `plugins/grok-build/user-hooks.py`, by which a person puts Yard's hooks into the hooks file of
//! Grok Build's Agents Window, `~/.cursor/hooks.json`, and takes them out: run as the guide says,
//! in a home of its own. Whatever else the file holds stays as it was, and a file the tool cannot
//! read, interpret or safely replace keeps its bytes.

mod conflicts;
mod refused;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::{Value, json};

use super::grok_build::HOOK;
use super::read;
use crate::common::snapshot::snapshot;
use crate::common::yard::grok_build::{HOOKS_TOOL, WINDOW_HOOKS, WINDOW_PLUGIN, user_hooks};
use crate::common::{Scratch, stderr, stdout, workspace};

/// A person's home.
struct Home(Scratch);

impl Home {
    fn new() -> Self {
        Self(Scratch::empty())
    }

    /// A home whose hooks file holds `text`.
    fn holding(text: impl AsRef<[u8]>) -> Self {
        let home = Self::new();
        home.put(".cursor/hooks.json", text);
        home
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.home().join(path)
    }

    fn put(&self, path: &str, text: impl AsRef<[u8]>) {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn hooks(&self) -> PathBuf {
        self.at(".cursor/hooks.json")
    }

    fn text(&self) -> String {
        fs::read_to_string(self.hooks()).unwrap()
    }

    fn held(&self) -> Value {
        serde_json::from_str(&self.text()).unwrap()
    }

    fn run(&self, args: &[&str]) -> Output {
        user_hooks(&self.0.home(), args)
    }

    /// What the tool says as it does `action`.
    fn does(&self, action: &str) -> String {
        let output = self.run(&[action]);
        assert!(output.status.success(), "{action}: {}", stderr(&output));
        stdout(&output)
    }

    /// Why the tool refuses `action`, which leaves every file of the home as it was.
    fn refuses(&self, action: &str) -> String {
        let before = snapshot(&self.0.home());
        let output = self.run(&[action]);
        let said = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{action}: {said}");
        assert!(!said.contains("Traceback"), "{said}");
        assert_eq!(snapshot(&self.0.home()), before, "{action} changed a file");
        said
    }
}

/// A hooks file with hooks and settings of the person's own, in no order of the tool's.
const OWN: &str = r#"{
  "version": 1,
  "zeta": [
    1,
    2.5,
    "é",
    null
  ],
  "hooks": {
    "stop": [
      {
        "command": "./notify.sh"
      }
    ],
    "afterFileEdit": [
      {
        "matcher": "Write",
        "command": "fmt --quiet"
      }
    ],
    "preToolUse": [
      {
        "type": "prompt",
        "prompt": "Is this safe?"
      },
      {
        "command": "audit",
        "failClosed": true
      }
    ]
  },
  "alpha": {
    "b": 1,
    "a": 2
  }
}
"#;

/// A hooks file whose `event` holds `entry` alone.
fn with(event: &str, entry: &Value) -> String {
    json!({"version": 1, "hooks": { event: [entry] }}).to_string()
}

/// How often `command` stands in each event of `held`'s hooks.
fn counts(held: &Value, command: &str) -> Vec<(String, usize)> {
    let events = held["hooks"].as_object().unwrap().iter();
    let counted = events.map(|(event, entries)| {
        let entries = entries.as_array().unwrap().iter();
        (
            event.clone(),
            entries.filter(|entry| entry["command"] == command).count(),
        )
    });
    counted.filter(|(_, count)| *count > 0).collect()
}

#[test]
fn an_explicit_install_registers_each_desktop_event_once_and_a_second_changes_nothing() {
    let committed = read(WINDOW_HOOKS);
    let each: Vec<(String, usize)> = {
        let events = committed["hooks"].as_object().unwrap().keys();
        events.map(|event| (event.clone(), 1)).collect()
    };
    // Where the client keeps no hooks yet, the file is what the tool defines and nothing more.
    let home = Home::new();
    let said = home.does("install");
    assert!(said.contains(".cursor/hooks.json"), "{said}");
    assert_eq!(home.held(), committed);
    for home in [home, Home::holding(OWN)] {
        home.does("install");
        assert_eq!(counts(&home.held(), HOOK), each);
        let (text, written) = (home.text(), fs::metadata(home.hooks()).unwrap());
        assert!(home.does("install").contains("already"));
        assert_eq!(home.text(), text);
        // The file is not even written again.
        let after = fs::metadata(home.hooks()).unwrap();
        assert_eq!(after.modified().unwrap(), written.modified().unwrap());
    }
}

#[test]
fn an_install_adds_the_events_that_miss_the_hook_and_keeps_what_the_person_set_on_the_others() {
    let mut held = read(WINDOW_HOOKS);
    held["hooks"].as_object_mut().unwrap().remove("stop");
    let mine = json!([{"command": HOOK, "timeout": 30, "failClosed": true}]);
    held["hooks"]["preToolUse"] = mine.clone();
    let home = Home::holding(held.to_string());
    home.does("install");
    assert_eq!(home.held()["hooks"]["preToolUse"], mine);
    assert_eq!(
        home.held()["hooks"]["stop"],
        read(WINDOW_HOOKS)["hooks"]["stop"]
    );
    home.does("remove");
    let hooks = home.held()["hooks"].as_object().unwrap().clone();
    assert!(hooks.values().all(|entries| *entries == json!([])));
}

#[test]
fn removal_leaves_every_other_setting_and_hook_in_its_order_and_a_second_changes_nothing() {
    let home = Home::holding(OWN);
    fs::set_permissions(home.hooks(), fs::Permissions::from_mode(0o640)).unwrap();
    home.does("install");
    assert_ne!(home.text(), OWN);
    // The hooks of the person's own run first, as they did.
    assert_eq!(home.held()["hooks"]["stop"][0]["command"], "./notify.sh");
    home.does("remove");
    // The lists the install opened stay, empty: whether one was there before, nobody can tell.
    let mut held = home.held();
    let hooks = held["hooks"].as_object_mut().unwrap();
    hooks.retain(|_, entries| *entries != json!([]));
    assert_eq!(held, serde_json::from_str::<Value>(OWN).unwrap());
    let removed = home.text();
    let mode = fs::metadata(home.hooks()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    assert!(home.does("remove").contains("no hook"));
    assert_eq!(home.text(), removed);
    assert_eq!(
        snapshot(&home.at(".cursor")).len(),
        1,
        "a file was left behind"
    );
    // Where each event has its list already, the file comes back byte for byte.
    home.does("install");
    home.does("remove");
    assert_eq!(home.text(), removed);
    // Where there is no file, removal makes none.
    let none = Home::new();
    none.does("remove");
    assert!(!none.at(".cursor").exists());
}

#[test]
fn an_install_writes_only_its_own_entries_and_keeps_every_other_byte() {
    // Four spaces deep, on lines that end as on Windows, with values another writer would change.
    let spelled = "{\r\n    \"version\": 1,\r\n    \"x\": [1, 2],\r\n    \
        \"n\": [1e2, 0.12345678901234567890123, 1.10, 9007199254740993],\r\n    \
        \"caf\\u00e9\" : \"\\ud83d\\ude00 \\/\",\r\n    \"hooks\": {\r\n        \
        \"stop\": [],\r\n        \"afterFileEdit\": [ {\"command\": \"open https:\\/\\/x.org\"} ]\r\n    \
        }\r\n}";
    let home = Home::holding(spelled);
    home.does("install");
    let installed = home.text();
    assert_eq!(counts(&home.held(), HOOK).len(), 7);
    let before_hooks = spelled.split_once("\"stop\": [").unwrap().0;
    assert!(installed.starts_with(before_hooks), "{installed}");
    assert!(installed.ends_with("\r\n    }\r\n}"), "{installed}");
    let kept = r#""afterFileEdit": [ {"command": "open https:\/\/x.org"} ]"#;
    assert!(installed.contains(kept), "{installed}");
    assert!(
        !installed.replace("\r\n", "").contains('\n'),
        "{installed:?}"
    );
    home.does("remove");
    // What is left of the install is the empty list of each event that had none.
    let removed = home.text();
    assert!(
        removed.starts_with(&format!("{before_hooks}\"stop\": [],")),
        "{removed}"
    );
    assert!(removed.contains(kept), "{removed}");

    // On one line, and written by hand with the hook between two of the person's own.
    let own = json!({"command": HOOK});
    let line = format!(
        "{{\"version\":1,\"hooks\":{{\"stop\":[{own}, {{\"command\":\"a\"}} ,{own},{{\"command\":\"b\"}},{own} ]}}}}"
    );
    let home = Home::holding(line);
    home.does("remove");
    let left = r#"{"version":1,"hooks":{"stop":[{"command":"a"},{"command":"b"} ]}}"#;
    assert_eq!(home.text(), left);
    home.does("install");
    assert_eq!(home.text().lines().count(), 1);
    home.does("remove");
    assert!(
        home.text().starts_with(left.trim_end_matches("}}")),
        "{}",
        home.text()
    );
}

#[test]
fn a_prompt_that_only_names_the_command_is_the_person_s_own() {
    let prompt = json!({"type": "prompt", "prompt": "Safe?", "command": HOOK});
    let home = Home::holding(with("stop", &prompt));
    home.does("install");
    assert_eq!(home.held()["hooks"]["stop"][0], prompt);
    assert_eq!(home.held()["hooks"]["stop"][1]["command"], HOOK);
    home.does("remove");
    assert_eq!(home.held()["hooks"]["stop"], json!([prompt]));
}

#[test]
fn the_tool_does_nothing_until_it_is_told_which_of_the_two_to_do() {
    for args in [&[][..], &["installs"], &["install", "remove"], &["--help"]] {
        let home = Home::new();
        let output = home.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("user-hooks.py install"),
            "{args:?}"
        );
        assert!(!home.at(".cursor").exists(), "{args:?}");
    }
}

/// The tool and its definitions lie beside the plugin, where no client that is given the plugin
/// finds them.
#[test]
fn the_tool_and_its_definitions_lie_outside_the_plugin_they_serve() {
    for path in [HOOKS_TOOL, WINDOW_HOOKS] {
        assert!(workspace().join(path).is_file(), "{path}");
        assert!(!Path::new(path).starts_with(WINDOW_PLUGIN), "{path}");
    }
}
