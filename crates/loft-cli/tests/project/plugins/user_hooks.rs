//! `plugins/grok-build/user-hooks.py`, by which a person puts Yard's hooks into the hooks file of
//! Grok Build's Agents Window, `~/.cursor/hooks.json`, and takes them out: run as the guide says,
//! in a home of its own. Whatever else the file holds stays as it was, and a file the tool cannot
//! read, interpret or safely replace keeps its bytes.

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::{Value, json};

use super::grok_build::HOOK;
use super::read;
use crate::common::snapshot::snapshot;
use crate::common::yard::grok_build::{
    HOOKS_TOOL, WINDOW_HOOKS, WINDOW_PLUGIN, earlier_hooks, python, three_plugins, user_hooks,
};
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
    assert_eq!(home.held(), json!({"version": 1, "hooks": {}}));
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
    assert_eq!(home.text(), OWN);
    let mode = fs::metadata(home.hooks()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    assert!(home.does("remove").contains("no hook"));
    assert_eq!(home.text(), OWN);
    assert_eq!(
        snapshot(&home.at(".cursor")).len(),
        1,
        "a file was left behind"
    );
    // Where there is no file, removal makes none.
    let none = Home::new();
    none.does("remove");
    assert!(!none.at(".cursor").exists());
}

#[test]
fn a_file_the_tool_cannot_interpret_keeps_its_bytes() {
    let ours = json!({"command": HOOK}).to_string();
    let cases = [
        (String::new(), "JSON"),
        ("{\"version\": 1, \"hooks\": {".to_owned(), "JSON"),
        ("\u{feff}{\"version\": 1, \"hooks\": {}}".to_owned(), "JSON"),
        (
            "// mine\n{\"version\": 1, \"hooks\": {}}".to_owned(),
            "JSON",
        ),
        (
            "{\"version\": 1, \"hooks\": {}, \"x\": NaN}".to_owned(),
            "JSON",
        ),
        (
            "{\"version\": 1, \"hooks\": {}, \"x\": 1e999}".to_owned(),
            "JSON",
        ),
        // Two spellings of one key are one setting to the client and another to a reader.
        (
            format!("{{\"version\": 1, \"hooks\": {{\"stop\": [{ours}], \"stop\": []}}}}"),
            "twice",
        ),
        ("[]".to_owned(), "object"),
        ("{\"hooks\": {}}".to_owned(), "version"),
        ("{\"version\": 0, \"hooks\": {}}".to_owned(), "version"),
        ("{\"version\": true, \"hooks\": {}}".to_owned(), "version"),
        ("{\"version\": \"1\", \"hooks\": {}}".to_owned(), "version"),
        ("{\"version\": 1}".to_owned(), "hooks"),
        ("{\"version\": 1, \"hooks\": []}".to_owned(), "hooks"),
        (
            "{\"version\": 1, \"hooks\": {\"stop\": {}}}".to_owned(),
            "stop",
        ),
        (
            "{\"version\": 1, \"hooks\": {\"stop\": [\"x\"]}}".to_owned(),
            "stop",
        ),
        // A group of another client's format, which costs the Agents Window the whole file.
        (
            with(
                "stop",
                &json!({"hooks": [{"type": "command", "command": "x"}]}),
            ),
            "stop",
        ),
    ];
    for (text, why) in cases {
        let home = Home::holding(&text);
        let said = home.refuses("install");
        assert!(said.contains(why), "{text}: {said}");
        assert!(said.contains("hooks.json"), "{text}: {said}");
        assert_eq!(home.refuses("remove"), said, "{text}");
    }
    let home = Home::holding(b"{\"version\": 1, \"hooks\": {}, \"x\": \"\xff\"}");
    home.refuses("install");
}

#[test]
fn a_file_the_tool_cannot_safely_replace_keeps_its_bytes_and_its_link() {
    // A link, as from a folder of settings kept elsewhere, would become a file beside its target.
    let home = Home::new();
    home.put("dotfiles/hooks.json", OWN);
    fs::create_dir(home.at(".cursor")).unwrap();
    symlink(home.at("dotfiles/hooks.json"), home.hooks()).unwrap();
    assert!(home.refuses("install").contains("link"));
    assert!(home.hooks().is_symlink());
    let home = Home::new();
    home.put("dotfiles/hooks.json", OWN);
    symlink(home.at("dotfiles"), home.at(".cursor")).unwrap();
    assert!(home.refuses("install").contains("link"));
    // Nor is a link that leads nowhere a file that is not there.
    let home = Home::new();
    fs::create_dir(home.at(".cursor")).unwrap();
    symlink(home.at("gone"), home.hooks()).unwrap();
    assert!(stderr(&home.run(&["install"])).contains("link"));
    assert!(home.hooks().is_symlink() && !home.at("gone").exists());
    let home = Home::new();
    home.put("dotfiles/hooks.json", OWN);
    fs::create_dir(home.at(".cursor")).unwrap();
    fs::hard_link(home.at("dotfiles/hooks.json"), home.hooks()).unwrap();
    assert!(home.refuses("install").contains("link"));

    let home = Home::new();
    fs::create_dir_all(home.hooks()).unwrap();
    assert!(home.refuses("install").contains("file"));
    let home = Home::holding(OWN);
    fs::set_permissions(home.hooks(), fs::Permissions::from_mode(0o444)).unwrap();
    home.refuses("install");
    let home = Home::holding(OWN);
    let folder = home.at(".cursor");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    home.refuses("install");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs the tool's install in `home` with `broken`, Python that changes what it calls.
fn install_while(home: &Home, broken: &str) -> String {
    let script = format!(
        "import os, runpy, sys\nfrom pathlib import Path\nhooks = Path(sys.argv.pop(1))\n{broken}\n\
         sys.argv = sys.argv[1:]\nrunpy.run_path(sys.argv[0], run_name='__main__')\n"
    );
    let mut command = python(&home.0.home());
    command.args(["-c", &script]).arg(home.hooks());
    command.arg(workspace().join(HOOKS_TOOL)).arg("install");
    let output = command.output().unwrap();
    let said = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(!said.contains("Traceback"), "{said}");
    assert_eq!(
        snapshot(&home.at(".cursor")).len(),
        1,
        "a file was left behind"
    );
    said
}

#[test]
fn a_write_that_fails_or_meets_another_change_leaves_the_file_as_it_stands() {
    let home = Home::holding(OWN);
    let said = install_while(
        &home,
        "def fails(*_):\n    raise OSError('no room')\nos.replace = fails",
    );
    assert!(said.contains("no room"), "{said}");
    assert_eq!(home.text(), OWN);
    // Another program wrote the file between the tool's read and its write.
    let said = install_while(
        &home,
        "sync = os.fsync\ndef changes(file):\n    hooks.write_text('{}')\n    sync(file)\n\
         os.fsync = changes",
    );
    assert!(said.contains("changed"), "{said}");
    assert_eq!(home.text(), "{}");
    // As under `sudo`, whose user would own a file the person's client then could not read.
    let said = install_while(&home, "os.geteuid = lambda: os.stat(hooks).st_uid + 1");
    assert!(said.contains("another user"), "{said}");
}

#[test]
fn another_way_to_run_the_hook_is_reported_and_neither_joined_by_a_second_nor_deleted() {
    let path = format!("/opt/loft/bin/{HOOK}");
    let cases = [
        ("sessionStart", json!({"command": path})),
        (
            "sessionStart",
            json!({"command": "loft yard hook --provider=grok-build"}),
        ),
        ("preToolUse", json!({"command": HOOK, "matcher": "Shell"})),
        ("stop", json!({"command": "loft yard claude hook"})),
        ("stop", json!({"command": "~/bin/loft-yard-hook.sh"})),
        // An event the tool gives no hook.
        ("preCompact", json!({"command": HOOK})),
    ];
    for (event, entry) in cases {
        let home = Home::holding(with(event, &entry));
        let said = home.refuses("install");
        assert!(said.contains(event), "{said}");
        assert!(said.contains(entry["command"].as_str().unwrap()), "{said}");
        // Removal takes out the tool's own and says which it left.
        let mut both = read(WINDOW_HOOKS);
        both["hooks"][event] = json!([entry]);
        let home = Home::holding(both.to_string());
        let output = home.run(&["remove"]);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert!(stderr(&output).contains(event), "{}", stderr(&output));
        assert_eq!(
            home.held(),
            json!({"version": 1, "hooks": { event: [entry] }})
        );
    }
    // The tool's own command twice for one event would run twice.
    let twice = json!({"version": 1, "hooks": {"stop": [{"command": HOOK}, {"command": HOOK}]}});
    let home = Home::holding(twice.to_string());
    assert!(home.refuses("install").contains("stop"));
    home.does("remove");
    assert_eq!(home.held(), json!({"version": 1, "hooks": {}}));
    // A command that only speaks of a yard is the person's own.
    let home = Home::holding(with("stop", &json!({"command": "yard-lights hook"})));
    home.does("install");
}

#[test]
fn an_earlier_copy_of_the_plugin_with_hooks_of_its_own_is_replaced_before_the_hooks_are_installed()
{
    let home = Home::new();
    // An earlier version of the plugin registered the same hooks itself.
    let earlier = earlier_hooks(&three_plugins(&home.0.home()));
    let said = home.refuses("install");
    let named = format!("{}: {HOOK}", earlier.display());
    assert!(said.contains(&named), "{said}");
    fs::remove_dir_all(earlier.parent().unwrap()).unwrap();
    // Neither the Terminal UI's plugin nor Claude Code's stands in the way, and none is touched.
    let before = snapshot(&home.0.home());
    home.does("install");
    let mut after = snapshot(&home.0.home());
    assert!(after.remove(".cursor/hooks.json").is_some());
    assert_eq!(after, before);

    // The client also runs the hooks of Claude Code's settings.
    let home = Home::new();
    let other = HOOK.replace("loft", "/opt/loft");
    let settings = json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": other}]}]}});
    home.put(".claude/settings.json", settings.to_string());
    let said = home.refuses("install");
    assert!(
        said.contains(&format!(".claude/settings.json: {other}")),
        "{said}"
    );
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
