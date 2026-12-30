//! Running `loft yard` commands in a scratch tree, in front of the git simulator and a clock:
//! a repository on a branch, with the person git names, each command's JSON held to its
//! schema, and its input written beside the tree so that the tree holds only what the command
//! writes.

pub mod claude;
pub mod events;
pub mod github_copilot;
pub mod grok_build;
pub mod records;
pub mod stream;

use std::fs;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
use std::process::{Child, Output, Stdio};

use loft_ports::lock::{self, Locked};
use serde_json::{Map, Value, json};
use software_plant::{Clock, GitScenario};

use crate::common::base::based_on_now;
use crate::common::snapshot::snapshot;
use crate::common::yard::on_head as on;
use crate::common::{EPOCH, Scratch, eventually, schema, workspace};

/// The directory of the live copies of the session files of `branch`'s Yard Log in the worktree
/// whose top is `tree`, in its git directory, `.git`.
pub fn live_at(tree: &std::path::Path, branch: &str) -> PathBuf {
    yardlog_store::session::live_dir(&tree.join(".git/yard"), branch)
}

/// The commit HEAD names in a repository [`Yard::with_spec`] makes.
pub const HEAD: &str = "feed0000feed0000feed0000feed0000feed0000";

/// The branch the scratch repository is on.
pub const BRANCH: &str = "feat/shelf";

/// A scratch repository for the yard commands.
pub struct Yard {
    pub scratch: Scratch,
    pub git: GitScenario,
    pub clock: Clock,
}

impl Yard {
    /// The shell of an agent that works in the repository, which runs `line` with the program `loft`
    /// for its `loft`. A host names its session to that shell in a variable of its own.
    #[cfg(unix)]
    pub fn agent_shell(&self, loft: &str, line: &str) -> Command {
        let line = line.replace("loft yard", &format!("'{loft}' yard"));
        // What the shell's `loft` inherits is what any other run is given, the simulated git first.
        let usual = self.scratch.command(Some(&self.git), &self.clock);
        let mut command = Command::new("sh");
        for (name, value) in usual.get_envs() {
            match value {
                Some(value) if name == "PATH" => {
                    let path = [PathBuf::from(value), "/usr/bin".into(), "/bin".into()];
                    command.env(name, std::env::join_paths(path).unwrap())
                }
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command.current_dir(&self.scratch.0).args(["-c", &line]);
        command
    }

    /// An empty repository on [`BRANCH`] whose person is named, at [`EPOCH`].
    pub fn new() -> Self {
        Self::on(BRANCH)
    }

    /// An empty repository on `branch` whose person is named, at [`EPOCH`].
    pub fn on(branch: &str) -> Self {
        Self {
            scratch: Scratch::empty(),
            git: GitScenario::clean_on(branch)
                .with_config("user.name", "Ada Reader")
                .with_config("user.email", "ada@example.com"),
            clock: Clock::fixed(EPOCH),
        }
    }

    /// [`Yard::new`], in which the person turned Yard Client on with `loft.yard`, as in a
    /// repository that keeps only Yard Log and has opened none yet: an adapter acts there before
    /// any write, where in an empty repository it does nothing.
    pub fn opted_in() -> Self {
        let mut yard = Self::new();
        yard.git = yard.git.with_config("loft.yard", "true");
        yard
    }

    /// The Reading List's `spec/` in a repository on `feature`, whose base for `develop` holds
    /// the tree as it is now and whose HEAD is [`HEAD`], with the person named, at [`EPOCH`].
    pub fn with_spec() -> Self {
        let scratch = Scratch::with_reading_list();
        let git = spec_based_on_now(&scratch);
        Self {
            scratch,
            git,
            clock: Clock::fixed(EPOCH),
        }
    }

    /// Makes the tree as it now is the base [`Yard::with_spec`] compares with, so that a test
    /// can change what the base already holds.
    pub fn rebased(&mut self) {
        self.git = spec_based_on_now(&self.scratch);
    }

    /// Runs `loft` itself, not `loft yard`, with `args`, printing JSON.
    pub fn loft(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.extend_from_slice(&["--format", "json"]);
        let output = self.scratch.loft_with(&all, Some(&self.git), &self.clock);
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// Runs `loft yard` with `args`, printing JSON.
    pub fn run(&self, args: &[&str]) -> Output {
        self.run_under(args, &[])
    }

    /// [`Self::run`], with `variables` set in the command's environment.
    pub fn run_under(&self, args: &[&str], variables: &[(&str, &str)]) -> Output {
        let mut all = vec!["yard"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--format", "json"]);
        self.scratch
            .command(Some(&self.git), &self.clock)
            .envs(variables.iter().copied())
            .args(&all)
            .output()
            .unwrap()
    }

    /// Starts `loft yard` with `args`, printing JSON, and gives the running process, its
    /// standard output piped.
    pub fn spawn(&self, args: &[&str]) -> Child {
        self.spawn_with(args, &[])
    }

    /// [`Self::spawn`], with `variables` set in the command's environment.
    pub fn spawn_with(&self, args: &[&str], variables: &[(&str, &str)]) -> Child {
        let mut all = vec!["yard"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--format", "json"]);
        self.scratch
            .command(Some(&self.git), &self.clock)
            .envs(variables.iter().copied())
            .args(&all)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Holds the lock of `branch`'s Yard Log, as a write of it does; a command on that branch has
    /// made the lock's file.
    pub fn hold_lock(&self, branch: &str) -> Locked {
        let locks = self.scratch.0.join(".git/yard");
        let log = locks.join(format!("{}.lock", branch.replace('/', "%2F")));
        assert!(log.exists(), "{:?}", snapshot(&locks).keys());
        lock::lock(&log).unwrap()
    }

    /// The file beside the tree that holds a command's input.
    fn input(&self, text: &str) -> PathBuf {
        let path = self.scratch.home().join("input.json");
        fs::write(&path, text).unwrap();
        path
    }

    /// Runs `loft yard` with `args` and `--input` naming a file that holds `input`.
    pub fn run_with(&self, args: &[&str], input: &str) -> Output {
        self.run_with_under(args, input, &[])
    }

    /// [`Self::run_with`], with `variables` set in the command's environment.
    pub fn run_with_under(&self, args: &[&str], input: &str, variables: &[(&str, &str)]) -> Output {
        let path = self.input(input);
        let mut all = args.to_vec();
        all.extend_from_slice(&["--input", path.to_str().unwrap()]);
        self.run_under(&all, variables)
    }

    /// Writes `batch` as session `session`'s main agent, with `extra` arguments.
    pub fn write(&self, session: &str, batch: &str, extra: &[&str]) -> Value {
        let mut args = vec!["write", "--session", session];
        args.extend_from_slice(extra);
        let output = self.run_with(&args, batch);
        document("write", &output)
    }

    /// Reads Yard Log as session `session`'s main agent, with `extra` arguments.
    pub fn read(&self, session: &str, extra: &[&str]) -> Value {
        let mut args = vec!["read", "--session", session];
        args.extend_from_slice(extra);
        document("read", &self.run(&args))
    }

    /// Records the person's answers given in the terminal, for session `session`.
    pub fn answer(&self, session: &str, answers: &str) -> Value {
        document(
            "answer",
            &self.run_with(&["answer", "--session", session], answers),
        )
    }

    /// The folder of the branch's Yard Log.
    pub fn folder(&self, branch: &str) -> PathBuf {
        self.scratch.0.join(".yard").join(branch)
    }

    /// The path of the root of `branch`'s Yard Log from the top of the tree, and its text as the
    /// tree holds it.
    pub fn root_of(&self, branch: &str) -> (String, String) {
        let root = format!(".yard/{branch}/yardlog.yaml");
        let text = fs::read_to_string(self.scratch.0.join(&root)).unwrap();
        (root, text)
    }

    /// `git` as it is once `revision` holds `branch`'s Yard Log as the tree holds it now, brought
    /// there by one commit, as a squash makes.
    pub fn held_by(&self, git: GitScenario, revision: &str, branch: &str) -> GitScenario {
        let (root, text) = self.root_of(branch);
        let git = git.holding(revision, &root, &text);
        self.brought_by(git, revision, branch, ("b0b0b0b", EPOCH))
    }

    /// `git` as it is once `commit`, made at the time beside it in seconds since the epoch, brought
    /// to `revision` `branch`'s Yard Log as the tree holds it now.
    pub fn brought_by(
        &self,
        git: GitScenario,
        revision: &str,
        branch: &str,
        commit: (&str, u64),
    ) -> GitScenario {
        let (root, text) = self.root_of(branch);
        git.bringing(revision, &root, root_key(&text), commit)
    }

    /// `git` as it is once the merge commit `merge` brought into `base` another branch, cut from
    /// `branch` after the commit that wrote its Yard Log; `branch` has gone on to the commit `tip`
    /// since, and holds its Yard Log as the tree does now.
    pub fn cut_and_merged(
        &self,
        git: GitScenario,
        base: &str,
        (branch, tip): (&str, &str),
        merge: &str,
    ) -> GitScenario {
        let (first, wrote, cut) = ("d0d0d0d", "a1a1a1a", "5a5a5a5");
        let (root, text) = self.root_of(branch);
        git.descending(wrote, &[first])
            .changing(wrote, EPOCH, &[&root])
            .descending(cut, &[wrote])
            .descending(merge, &[first, cut])
            .descending(tip, &[wrote])
            .holding(branch, &root, &text)
            .at_tip(base, merge)
            .at_tip(branch, tip)
    }

    /// Makes `revision` hold the Yard Log of [`BRANCH`] as the tree holds it now.
    pub fn hold(&mut self, revision: &str) {
        self.git = self.held_by(self.git.clone(), revision, BRANCH);
    }

    /// Makes `branch`'s Yard Log, written in this `loft`'s format, name the format `to` instead,
    /// as a `loft` of another format would have written it.
    pub fn reformat(&self, branch: &str, to: &str) {
        let root = self.folder(branch).join("yardlog.yaml");
        let text = fs::read_to_string(&root).unwrap();
        let current = format!("format: {}\n", yardlog::Format::CURRENT);
        assert!(text.starts_with(&current), "{text}");
        fs::write(
            &root,
            text.replacen(&current, &format!("format: {to}\n"), 1),
        )
        .unwrap();
    }

    /// The directory of the live copies of the session files of `branch`'s Yard Log, in the
    /// worktree's git directory.
    pub fn live(&self, branch: &str) -> PathBuf {
        live_at(&self.scratch.0, branch)
    }

    /// Records each of `sessions` as heard at its time, and no other, as the page server records
    /// its mod's beat.
    pub fn heard(&self, sessions: &[(&str, &str)]) {
        let home = self.scratch.home().join(".yard");
        fs::create_dir_all(&home).unwrap();
        let heard: Map<String, Value> = (sessions.iter())
            .map(|(session, at)| ((*session).to_owned(), json!(at)))
            .collect();
        fs::write(home.join("sessions.json"), Value::Object(heard).to_string()).unwrap();
    }

    /// The file `name` of `~/.yard/`, as JSON.
    pub fn home_file(&self, name: &str) -> Value {
        let path = self.scratch.home().join(".yard").join(name);
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }
}

/// A repository on `feature` whose base for `develop` holds `scratch`'s tree as it now is, whose
/// HEAD is [`HEAD`], with the person named.
fn spec_based_on_now(scratch: &Scratch) -> GitScenario {
    based_on_now(scratch)
        .base("HEAD", HEAD)
        .with_config("user.name", "Ada Reader")
        .with_config("user.email", "ada@example.com")
}

/// A repository on `branch` whose HEAD is [`HEAD`], with the person named.
pub fn on_head(branch: &str) -> GitScenario {
    GitScenario::clean_on(branch)
        .base("HEAD", HEAD)
        .with_config("user.name", "Ada Reader")
        .with_config("user.email", "ada@example.com")
}

/// The key that the text of a Yard Log's root gives as its own.
pub fn root_key(text: &str) -> &str {
    let mut lines = text.lines();
    lines.find_map(|line| line.strip_prefix("key: ")).unwrap()
}

/// The JSON document `output` holds, after asserting that the schema of `loft yard <command>`
/// holds it.
pub fn document(command: &str, output: &Output) -> Value {
    let path = workspace().join(format!("schemas/yard-{command}.json"));
    let schema = fs::read_to_string(path).unwrap();
    schema::conforming(&output.stdout, &schema)
}

/// The block whose id is `id` in a read's result, from any stage.
pub fn block<'a>(read: &'a Value, id: &str) -> &'a Value {
    read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|stage| std::iter::once(stage).chain(stage["blocks"].as_array().unwrap().iter()))
        .find(|block| block["id"] == id)
        .unwrap_or_else(|| panic!("no block `{id}` in {read}"))
}

/// A batch of a stage and one question, `q1`, sent or not.
pub const ASK: &str = r#"[
  {"id": "shape", "kind": "stage", "title": "Shape it", "status": "active"},
  {"id": "q1", "kind": "question", "stage": "shape", "prompt": "Which shelf?", "header": "Shelf",
   "options": [{"label": "Top", "recommended": true}, {"label": "Bottom"}], "ownWords": true}
]"#;

/// [`EPOCH`] as Yard Log writes it.
pub const EPOCH_TEXT: &str = "2026-01-01T00:00:00Z";

/// Writes `~/.yard/server.json` naming a server on `port`.
pub fn name_server(yard: &Yard, port: u16) {
    let dir = yard.scratch.home().join(".yard");
    fs::create_dir_all(&dir).unwrap();
    let server = json!({ "port": port, "pid": 1, "version": "2.2.1", "formats": ["yardlog/1"] });
    fs::write(dir.join("server.json"), server.to_string()).unwrap();
}

/// Sends [`ASK`] as session `session`'s main agent, and gives the submission's key.
pub fn send(yard: &Yard, session: &str) -> String {
    let written = yard.write(session, ASK, &["--send"]);
    written["submission"].as_str().unwrap().to_owned()
}

/// Waits on `submission` as session `session`'s main agent, with `extra` arguments.
pub fn wait(yard: &Yard, session: &str, submission: &str, extra: &[&str]) -> (Option<i32>, Value) {
    let mut args = vec!["wait", "--session", session, "--submission", submission];
    args.extend_from_slice(extra);
    let output = yard.run(&args);
    (output.status.code(), document("wait", &output))
}

/// Waits until a running wait has taken the submission's lease.
pub fn until_leased(yard: &Yard, submission: &str) {
    assert!(
        eventually(|| holder(yard, submission).exists()),
        "no wait took the lease"
    );
}

/// The Reading List's tree with the closed Yard Log of [`BRANCH`], now on `develop`.
pub fn merged() -> Yard {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(BRANCH), "s1", &[]);
    yard.git = on("develop");
    yard
}

/// Opens the Yard Log of the branch `git` is on as session `session`, with `extra` arguments to
/// its first write, and closes it.
pub fn closed(yard: &mut Yard, git: GitScenario, session: &str, extra: &[&str]) {
    yard.git = git;
    yard.write(session, ASK, extra);
    yard.run(&["close", "--session", session]);
}

/// The file in git's own directory that names the wait holding a submission's lease.
pub fn holder(yard: &Yard, submission: &str) -> PathBuf {
    holder_at(&yard.scratch.0, submission)
}

/// [`holder`], in the worktree whose top is `tree`.
pub fn holder_at(tree: &std::path::Path, submission: &str) -> PathBuf {
    let leases = tree.join(".git/yard/leases");
    leases.join(format!("{submission}.holder"))
}
