//! Each `loft yard` command that writes Yard Log, under each reason that keeps connected mode off:
//! it prints, exits and writes as it does with nothing set, and with connected mode on it puts what
//! it wrote into the outbox, which shows that the command does write.

use std::collections::BTreeMap;
use std::fs;
use std::process::Output;

use software_plant::remote::Remote;
use software_plant::{Clock, Installed};

use super::{MANIFEST, SETTING, manifest, remote, sign_in};
use crate::common::EPOCH;
use crate::common::remote::signed_in::sign_ins_file;
use crate::common::snapshot::{copy_tree, snapshot};
use crate::common::yard::{ASK, BRANCH, Yard, merged, send};
use crate::yard::assembly::{checked, endings, started};
use crate::yard::commands::settle;
use crate::yard::connected::mode::{entries, outbox};
use crate::yard::format::upgrade_totals::{CLAUDE, with_totals};

/// The commit the branch stands at when a command runs.
const LATER: &str = "c0ffee11c0ffee11c0ffee11c0ffee11c0ffee11";

/// What a reason changes of a tree that is signed in to a Yard Server.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Nothing,
    NoManifest,
    DamagedManifest,
    NoRemote,
    NoSignIns,
    /// The sign-in covers the remote alone.
    NoYardServer,
    /// The kept sign-ins become this text.
    SignIns(&'static str),
}

/// A reason that keeps connected mode off.
pub struct Reason {
    pub name: &'static str,
    setting: Option<&'static str>,
    variables: &'static [(&'static str, &'static str)],
    change: Change,
}

/// The reason `name` of a tree with [`SETTING`] true and no variable set, after `change`.
const fn changed(name: &'static str, change: Change) -> Reason {
    Reason {
        name,
        setting: Some("true"),
        variables: &[],
        change,
    }
}

/// The reason `name` of a tree that lacks nothing but `setting`, under `variables`.
const fn under(
    name: &'static str,
    setting: Option<&'static str>,
    variables: &'static [(&'static str, &'static str)],
) -> Reason {
    Reason {
        name,
        setting,
        variables,
        change: Change::Nothing,
    }
}

const ENDPOINT: (&str, &str) = ("LOFT_YARD_SERVER_ENDPOINT", "http://127.0.0.1:9");
const TOKEN: (&str, &str) = ("LOFT_YARD_SERVER_TOKEN", "a-token");
const NO_ENDPOINT: (&str, &str) = ("LOFT_YARD_SERVER_ENDPOINT", "");
const NO_TOKEN: (&str, &str) = ("LOFT_YARD_SERVER_TOKEN", "");

pub const REASONS: &[Reason] = &[
    under("the setting unset", None, &[]),
    under("both variables empty", None, &[NO_ENDPOINT, NO_TOKEN]),
    under("the setting false", Some("false"), &[]),
    under("the setting no boolean", Some("perhaps"), &[]),
    under("the address alone", Some("true"), &[ENDPOINT]),
    under("the token alone", Some("true"), &[TOKEN]),
    under("an empty token", Some("true"), &[ENDPOINT, NO_TOKEN]),
    under("an empty address", Some("true"), &[NO_ENDPOINT, TOKEN]),
    changed("no manifest", Change::NoManifest),
    changed("a damaged manifest", Change::DamagedManifest),
    changed("a manifest with no remote", Change::NoRemote),
    changed("no kept sign-in", Change::NoSignIns),
    changed("a sign-in over no Yard Server", Change::NoYardServer),
    changed("sign-ins that are no JSON", Change::SignIns("{")),
    changed("sign-ins with no `remotes`", Change::SignIns("{}")),
];

/// Connected mode on through the sign-in.
const ON: Reason = under("on", Some("true"), &[]);

/// Connected mode on through the sign-in, its address the same where the empty variables count as
/// unset.
const ON_WITH_EMPTY: Reason = under("on", Some("true"), &[NO_ENDPOINT, NO_TOKEN]);

impl Reason {
    /// The reason's files with neither its setting nor its variables.
    const fn plain(&self) -> Self {
        Self {
            name: self.name,
            setting: None,
            variables: &[],
            change: self.change,
        }
    }
}

impl Change {
    /// Makes the change to the files of `yard`, which is signed in to `remote`.
    pub fn make(self, yard: &Yard, remote: &Remote) {
        let at = yard.scratch.0.join(MANIFEST);
        let kept = sign_ins_file(&yard.scratch);
        match self {
            Self::Nothing => {}
            Self::NoManifest => fs::remove_file(at).unwrap(),
            Self::DamagedManifest => fs::write(at, "remote: [\n").unwrap(),
            Self::NoRemote => fs::write(at, manifest(None)).unwrap(),
            Self::NoSignIns => fs::remove_file(kept).unwrap(),
            Self::NoYardServer => sign_in(yard, remote, &[]),
            Self::SignIns(text) => fs::write(kept, text).unwrap(),
        }
    }
}

/// What a run gave: its exit status, both streams and the files of Yard Log, with each key, which
/// every run mints anew, and the seconds a wait took left out.
#[derive(Debug, PartialEq, Eq)]
pub struct Gave {
    pub code: Option<i32>,
    stdout: String,
    pub stderr: String,
    files: Vec<(String, String)>,
}

/// `text` with each UUID replaced by one word.
fn keyless(text: &str) -> String {
    let is_key = |word: &str| {
        word.len() == 36
            && word.bytes().enumerate().all(|(at, byte)| match at {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            })
    };
    let mut keyless = String::new();
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        let word = rest.get(..36).filter(|word| is_key(word));
        let taken = word.map_or(next.len_utf8(), str::len);
        keyless.push_str(word.map_or(&rest[..taken], |_| "<key>"));
        rest = &rest[taken..];
    }
    keyless
}

/// `text` with the short form of an Assembly's key, its last six characters, left out as well.
fn shortless(text: &str) -> String {
    const SHORT: &str = "\"short\":\"";
    let mut parts = text.split(SHORT);
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| text + SHORT + &part[6..])
}

/// `text` without the seconds that `loft yard wait` says it waited. They count how long the command
/// itself ran, on the machine's own clock, which the fixed [`Clock`] does not hold still: on a busy
/// machine one run may take a second longer than another. No other field a command here prints, and
/// nothing it writes to Yard Log, comes from that clock.
fn waitless(text: &str) -> String {
    const WAITED: &str = "\"waited\":";
    let Some((before, after)) = text.split_once(WAITED) else {
        return text.to_owned();
    };
    before.to_owned() + WAITED + after.trim_start_matches(|digit: char| digit.is_ascii_digit())
}

impl Gave {
    fn of(output: &Output, yard: &Yard) -> Self {
        let text = |bytes: &[u8]| keyless(&String::from_utf8_lossy(bytes));
        let files: BTreeMap<String, Vec<u8>> = snapshot(&yard.scratch.0.join(".yard"));
        let mut files: Vec<(String, String)> = files
            .iter()
            .map(|(path, bytes)| (keyless(path), text(bytes)))
            .collect();
        files.sort();
        Self {
            code: output.status.code(),
            stdout: waitless(&shortless(&text(&output.stdout))),
            stderr: text(&output.stderr),
            files,
        }
    }
}

/// A tree a command runs in as often as asked, each time as it first was.
pub struct Bench {
    pub yard: Yard,
    pub remote: Remote,
    args: Vec<String>,
    /// The git simulator, installed once for each value of [`SETTING`] that a reason names.
    gits: BTreeMap<Option<&'static str>, Installed>,
}

impl Bench {
    /// `yard`, signed in to a remote with a Yard Server, where `loft yard <args>` is to run. Its
    /// branch has a new commit, so that a write that adds no version of a block still adds one of
    /// `git.yaml`.
    pub fn new(mut yard: Yard, args: &[&str]) -> Self {
        yard.git = yard.git.committed(LATER, &[]);
        let remote = remote();
        sign_in(&yard, &remote, &["yard"]);
        let _ = fs::remove_dir_all(outbox(&yard));
        let kept = yard.scratch.plant().join("kept");
        copy_tree(&yard.scratch.0, &kept.join("tree"));
        copy_tree(&yard.scratch.home(), &kept.join("home"));
        let args = args.iter().map(|arg| (*arg).to_owned()).collect();
        let settings = REASONS.iter().map(|reason| reason.setting);
        let gits = settings
            .map(|setting| {
                let git = yard.git.clone();
                let git = setting.map_or(git.clone(), |value| git.with_config(SETTING, value));
                let dir = yard.scratch.plant().join(setting.unwrap_or("unset"));
                fs::create_dir_all(&dir).unwrap();
                (setting, git.install(&dir))
            })
            .collect();
        Self {
            yard,
            remote,
            args,
            gits,
        }
    }

    /// Puts back the tree and the home directory as they first were.
    fn restore(&self) {
        let kept = self.yard.scratch.plant().join("kept");
        for (name, dir) in [
            ("tree", self.yard.scratch.0.clone()),
            ("home", self.yard.scratch.home()),
        ] {
            fs::remove_dir_all(&dir).unwrap();
            copy_tree(&kept.join(name), &dir);
        }
    }

    /// What the command gives under `reason`, and how many entries it put.
    pub fn run(&self, reason: &Reason) -> (Gave, usize) {
        self.restore();
        reason.change.make(&self.yard, &self.remote);
        let mut command = self.yard.scratch.command(None, &self.yard.clock);
        let output = self.gits[&reason.setting]
            .apply(&mut command)
            .envs(reason.variables.iter().copied())
            .arg("yard")
            .args(&self.args)
            .args(["--format", "json"])
            .output()
            .unwrap();
        (Gave::of(&output, &self.yard), entries(&self.yard).len())
    }
}

/// Requires `loft yard <args>` in `yard` to write Yard Log, and to give under each reason what it
/// gives with nothing set.
fn alike(yard: Yard, args: &[&str]) {
    let bench = Bench::new(yard, args);
    for on in [ON, ON_WITH_EMPTY] {
        let (gave, put) = bench.run(&on);
        assert_eq!(gave.code, Some(0), "{args:?}: {gave:?}");
        assert!(put > 0, "{args:?} puts what it wrote: {gave:?}");
    }
    // With nothing set, what the command gives depends on the reason's change of the files alone.
    let mut plain: Vec<(Change, Gave)> = Vec::new();
    for reason in REASONS {
        if plain.iter().all(|(change, _)| *change != reason.change) {
            plain.push((reason.change, bench.run(&reason.plain()).0));
        }
        let mut known = plain.iter();
        let (_, plain) = known.find(|(change, _)| *change == reason.change).unwrap();
        let (gave, put) = bench.run(reason);
        assert_eq!(&gave, plain, "{args:?}: {}", reason.name);
        assert_eq!(put, 0, "{args:?}: {}", reason.name);
    }
    assert_eq!(bench.remote.requests().len(), 0, "{args:?}");
}

/// The path of a file beside the tree of `yard` that holds `text`.
pub fn input(yard: &Yard, text: &str) -> String {
    let path = yard.scratch.home().join("batch.json");
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

/// An open Yard Log whose question session `s1` sent, and the submission's key.
fn asked() -> (Yard, String) {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    (yard, submission)
}

#[test]
fn a_write_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let yard = Yard::new();
    let batch = input(&yard, ASK);
    alike(
        yard,
        &["write", "--session", "s1", "--send", "--input", &batch],
    );
}

#[test]
fn a_withdrawal_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let (yard, sent) = asked();
    alike(
        yard,
        &["withdraw", "--session", "s1", "--submission", &sent],
    );
}

#[test]
fn a_task_s_state_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let yard = Yard::new();
    let task = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"},
                   {"id": "t1", "kind": "task", "stage": "build", "title": "Build it"}]"#;
    yard.write("s1", task, &[]);
    alike(yard, &["task", "t1", "--state", "done", "--session", "s1"]);
}

#[test]
fn a_wait_that_takes_a_submission_up_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let (mut yard, sent) = asked();
    yard.heard(&[("s1", "2026-01-01T00:00:00Z")]);
    yard.clock = Clock::fixed(EPOCH + 61);
    let args = [
        "wait",
        "--session",
        "s2",
        "--timeout",
        "0",
        "--submission",
        &sent,
    ];
    alike(yard, &args);
}

#[test]
fn an_answer_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let (yard, _) = asked();
    let answers = input(&yard, r#"[{"block": "q1", "labels": ["Top"]}]"#);
    alike(yard, &["answer", "--session", "s1", "--input", &answers]);
}

#[test]
fn a_close_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    alike(yard, &["close", "--session", "s1"]);
}

#[test]
fn a_recorded_publish_gives_the_same_result_whatever_keeps_connected_mode_off() {
    alike(
        merged(),
        &["published", "--session", "s2", "--branch", BRANCH],
    );
}

#[test]
fn a_read_that_settles_a_merge_gives_the_same_result_whatever_keeps_connected_mode_off() {
    alike(settle::merged(), &["read", "--session", "s1"]);
}

#[test]
fn an_upgrade_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let yard = with_totals(&[("s2", CLAUDE)]);
    yard.reformat(BRANCH, "yardlog/1");
    alike(yard, &["upgrade"]);
}

#[test]
fn an_assembly_s_start_gives_the_same_result_whatever_keeps_connected_mode_off() {
    alike(Yard::new(), &["assembly", "start", "--session", "s1"]);
}

#[test]
fn an_assembly_s_pause_gives_the_same_result_whatever_keeps_connected_mode_off() {
    alike(started(), &["assembly", "pause", "--session", "s1"]);
}

#[test]
fn an_assembly_s_resume_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let paused = started();
    paused.run(&["assembly", "pause", "--session", "s1"]);
    alike(paused, &["assembly", "resume", "--session", "s1"]);
}

#[test]
fn an_assembly_s_check_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let yard = endings::at_qa();
    checked(&yard);
    let check = crate::yard::assembly::CHECK;
    alike(
        yard,
        &["assembly", "run", "--session", "s1", "--command", check],
    );
}

#[test]
fn an_assembly_s_return_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let back = [
        "assembly",
        "back",
        "--session",
        "s1",
        "--to",
        "order",
        "--reason",
        "Why",
    ];
    alike(endings::building(), &back);
}

#[test]
fn an_assembly_s_pull_request_gives_the_same_result_whatever_keeps_connected_mode_off() {
    let mut pr = vec!["assembly", "pr", "--session", "s1", "--number", "7"];
    pr.extend(["--state", "open", "--commit", "c7c7c7c"]);
    pr.extend(["--url", "https://forge.example/shelf/pull/7"]);
    alike(endings::approved_to_ship(), &pr);
}
