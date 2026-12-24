//! That a hook's transcript is never opened, and that nothing private a hook holds reaches what
//! the command prints, natively or as JSON, or what Yard keeps.

use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::{
    io::Write as _,
    path::PathBuf,
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    thread::JoinHandle,
};

use serde_json::{Value, json};

use super::native::{BOTH, Tool, merged};
use super::{SECRET, context, kept, open, piped, terminal, window, with};
use crate::common::yard::Yard;
use crate::common::{stderr, stdout};

/// The arguments of the command's two output modes.
const MODES: [&[&str]; 2] = [&[], &["--format", "json"]];

/// Private fields a client may send, with its transcript at `transcript`.
fn private(transcript: &Path) -> Vec<(&'static str, Option<Value>)> {
    vec![
        ("transcript_path", Some(json!(transcript))),
        ("transcriptPath", Some(json!(transcript))),
        ("prompt", Some(json!("SECRET prompt"))),
        ("tool_input", Some(json!({"command": "SECRET command"}))),
        ("toolInput", Some(json!({"command": "SECRET command"}))),
        ("tool_output", Some(json!("SECRET result"))),
        ("user_email", Some(json!("SECRET@example.com"))),
        ("SECRET-field", Some(json!("SECRET"))),
    ]
}

/// A start of each client, one of each that is refused, one of an event none serves, and a turn
/// of each with a tool call, all holding `private` fields, with the exit code of each.
fn hooks(yard: &Yard, private: &[(&str, Option<Value>)]) -> Vec<(Value, i32)> {
    let window = with(window(yard, "s2"), private);
    let terminal = with(terminal(yard, "s2"), private);
    let but = |hook: &Value, field, value| with(hook.clone(), &[(field, Some(value))]);
    let turns = BOTH.into_iter().flat_map(|client| {
        let runs = Tool::Runs("echo SECRET > SECRET-file");
        let edits = Tool::Writes("spec/SECRET.yaml");
        [
            client.prompt(yard, "s2", "turn-one"),
            client.begins(yard, "s2", "one", runs),
            client.ends(yard, "s2", "one", runs, true),
            client.begins(yard, "s2", "two", edits),
            client.ends(yard, "s2", "two", edits, true),
            client.stop(yard, "s2", "turn-one"),
        ]
    });
    // A client's own tool input stays what it is: the fields beside it are the private ones.
    let beside: Vec<_> = private
        .iter()
        .filter(|(name, _)| !matches!(*name, "tool_input" | "toolInput" | "tool_output"))
        .map(|(name, value)| ((*name).to_owned(), value.clone().unwrap()))
        .collect();
    let beside = Value::Object(beside.into_iter().collect());
    let turns = turns.map(|hook| (merged(hook, &beside), 0));
    let starts = [
        (but(&window, "workspace_roots", json!(["SECRET"])), 1),
        (but(&window, "session_id", json!("SECRET id")), 1),
        (but(&terminal, "cwd", json!("SECRET")), 1),
        (but(&window, "hook_event_name", json!("preCompact")), 0),
        (window, 0),
        (terminal, 0),
    ];
    starts.into_iter().chain(turns).collect()
}

#[test]
fn no_native_or_json_output_and_no_record_holds_the_hook_s_transcript_prompt_tool_or_email() {
    let yard = open();
    let transcript = yard.scratch.home().join("transcript.jsonl");
    fs::write(&transcript, "SECRET transcript").unwrap();
    // The first start marks the revision read, which the briefings after it all tell alike.
    context(&yard, &window(&yard, "s2"));
    let plain = context(&yard, &window(&yard, "s2"));
    for (hook, code) in hooks(&yard, &private(&transcript)) {
        for mode in MODES {
            let output = piped(&yard, hook.to_string().as_bytes(), mode);
            assert_eq!(output.status.code(), Some(code), "{hook}");
            for said in [stdout(&output), stderr(&output)] {
                assert!(!said.contains(SECRET), "{mode:?}: {said}");
            }
            // The native output is the reply itself, or nothing where the hook is refused.
            if mode.is_empty() && code == 0 {
                let native: Value = serde_json::from_slice(&output.stdout).unwrap();
                assert!(native.get("schema").is_none(), "{native}");
            } else if mode.is_empty() {
                assert_eq!(stdout(&output), "");
            }
        }
    }
    let missing = private(Path::new("/no/such"));
    for fields in [private(&transcript), missing] {
        assert_eq!(context(&yard, &with(window(&yard, "s2"), &fields)), plain);
    }
    for files in kept(&yard) {
        for (path, bytes) in files {
            assert!(!String::from_utf8_lossy(&bytes).contains(SECRET), "{path}");
        }
    }
}

/// A named pipe that says whether anything opened it to read: its writer's open returns only once
/// a reader opens it, so that not even a read whose text is thrown away goes unseen, and a reader
/// it lets through gets a line and then the end of the file, so that none is left waiting.
#[cfg(unix)]
pub struct Watched {
    pub path: PathBuf,
    done: Arc<AtomicBool>,
    writer: JoinHandle<bool>,
}

/// Writes to the pipe at `path` for each reader until `done`, and says whether there was any.
#[cfg(unix)]
fn feed(path: &Path, done: &AtomicBool) -> bool {
    let mut read = false;
    loop {
        let mut pipe = fs::OpenOptions::new().write(true).open(path).unwrap();
        if done.load(Ordering::SeqCst) {
            return read;
        }
        read = true;
        let _ = pipe.write_all(b"SECRET transcript\n");
    }
}

#[cfg(unix)]
impl Watched {
    pub fn at(path: PathBuf) -> Self {
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        let done = Arc::new(AtomicBool::new(false));
        let (told, fed) = (Arc::clone(&done), path.clone());
        let writer = std::thread::spawn(move || feed(&fed, &told));
        Self { path, done, writer }
    }

    /// Whether the pipe was opened to read before now.
    pub fn was_read(self) -> bool {
        self.done.store(true, Ordering::SeqCst);
        // Opened both ways, a pipe waits for no other end and lets its writer go.
        let mut both = fs::OpenOptions::new();
        let both = both.read(true).write(true).open(self.path).unwrap();
        let read = self.writer.join().unwrap();
        drop(both);
        read
    }
}

#[cfg(unix)]
#[test]
fn a_hook_never_opens_the_transcript_it_names_not_even_to_throw_it_away() {
    let yard = open();
    let pipe = yard.scratch.home().join("transcript.jsonl");
    // The watch does see a read whose text is thrown away.
    let control = Watched::at(pipe.with_extension("control"));
    drop(fs::read(&control.path).unwrap());
    assert!(control.was_read());
    let watched = Watched::at(pipe.clone());
    for (hook, code) in hooks(&yard, &private(&pipe)) {
        for mode in MODES {
            let output = piped(&yard, hook.to_string().as_bytes(), mode);
            assert_eq!(output.status.code(), Some(code), "{hook}");
        }
    }
    assert!(!watched.was_read(), "the transcript was opened");
}
