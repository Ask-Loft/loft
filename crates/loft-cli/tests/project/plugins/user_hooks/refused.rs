//! The hooks files the tool leaves as they are: those the client would drop or read otherwise than
//! the tool, those it cannot safely replace, and one that changes while it runs.

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::process::Output;

use serde_json::json;

use super::{HOOK, Home, OWN, counts, with};
use crate::common::snapshot::snapshot;
use crate::common::yard::grok_build::{HOOKS_TOOL, hooks_files, python};
use crate::common::{stderr, stdout, workspace};

#[test]
fn a_file_is_taken_or_refused_as_the_client_takes_or_drops_it() {
    for (taken, text) in hooks_files() {
        let home = Home::holding(&text);
        if !taken {
            let said = home.refuses("install");
            assert!(said.contains("client"), "{text}: {said}");
            continue;
        }
        let before = home.held();
        home.does("install");
        assert_eq!(counts(&home.held(), HOOK).len(), 7, "{text}");
        home.does("remove");
        // What was there is there again, beside an empty list for each event that had none.
        let mut after = home.held();
        let hooks = after["hooks"].as_object_mut().unwrap();
        hooks
            .retain(|event, entries| *entries != json!([]) || before["hooks"].get(event).is_some());
        assert_eq!(after, before, "{text}");
    }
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
        // Two spellings of one key are one setting to the client and another to a reader.
        (
            format!("{{\"version\": 1, \"hooks\": {{\"stop\": [{ours}], \"stop\": []}}}}"),
            "twice",
        ),
        // What reads as a comment in a string is no part of it to the client.
        (
            with("stop", &json!({"command": "ls src/**/*.rs"})),
            "comment",
        ),
        // Two hooks here, and to the client the one command `ls ab`.
        (
            with("stop", &json!({"command": "ls a/*"})).replace(
                r#"{"command":"ls a/*"}"#,
                r#"{"command":"ls a/*"},{"command":"ls */b"}"#,
            ),
            "comment",
        ),
        ("[]".to_owned(), "object"),
        ("{\"version\": 1}".to_owned(), "hooks"),
        ("{\"version\": 1, \"hooks\": []}".to_owned(), "hooks"),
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
fn install_with(home: &Home, broken: &str) -> Output {
    let script = format!(
        "import os, runpy, subprocess, sys\nfrom pathlib import Path\n\
         hooks = Path(sys.argv.pop(1))\nsys.argv = sys.argv[1:]\n{broken}\n\
         runpy.run_path(sys.argv[0], run_name='__main__')\n"
    );
    let mut command = python(&home.0.home());
    command.args(["-c", &script]).arg(home.hooks());
    command.arg(workspace().join(HOOKS_TOOL)).arg("install");
    let output = command.output().unwrap();
    let left = snapshot(&home.at(".cursor")).len();
    assert_eq!(left, 1, "a file was left behind");
    output
}

/// What the tool says as [`install_with`] is refused.
fn install_while(home: &Home, broken: &str) -> String {
    let output = install_with(home, broken);
    let said = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(!said.contains("Traceback"), "{said}");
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
    // Another program wrote the file between the tool's read and its write, up to the last call
    // before the one that puts the new file in place.
    for call in ["os.fsync", "os.chmod"] {
        let home = Home::holding(OWN);
        let broken = format!(
            "real = {call}\ndef changes(*given):\n    hooks.write_text('{{}}')\n    real(*given)\n\
             {call} = changes"
        );
        let said = install_while(&home, &broken);
        assert!(said.contains("changed"), "{call}: {said}");
        assert_eq!(home.text(), "{}", "{call}");
    }
    // One that made the file where there was none has it kept, even at the very last.
    let new = Home::new();
    let said = install_while(
        &new,
        "real = os.link\ndef made(*given):\n    hooks.write_text('{}')\n    real(*given)\n\
         os.link = made",
    );
    assert!(said.contains("changed"), "{said}");
    assert_eq!(new.text(), "{}");
    // As under `sudo`, whose user would own a file the person's client then could not read.
    let said = install_while(&home, "os.geteuid = lambda: os.stat(hooks).st_uid + 1");
    assert!(said.contains("another user"), "{said}");
}

#[test]
fn a_run_beside_another_of_the_tool_is_refused_and_the_first_goes_on() {
    let home = Home::holding(OWN);
    // The second runs from its start to its end while the first writes its file.
    let output = install_with(
        &home,
        "real = os.fsync\ndef beside(file):\n    second = subprocess.run([sys.executable, \
         sys.argv[0], 'remove'], capture_output=True, text=True)\n    \
         print(second.returncode, second.stderr, second.stdout, flush=True)\n    real(file)\n\
         os.fsync = beside",
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let said = stdout(&output);
    assert!(
        said.starts_with("1 ") && said.contains("another run"),
        "{said}"
    );
    assert_eq!(counts(&home.held(), HOOK).len(), 7);
}
