//! The world the conformance scenarios run in: a scratch repository with a home of its own, in
//! front of the git simulator. The translator reads its tree, its home and its clock from its
//! process, so each run of hooks is a process of this test binary, which plays the host's hook
//! command with the provider under test.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use std::process::ExitCode;

use clap::Parser as _;
use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use super::BOTH;
use super::hosts::Host;
use crate::cli::{Cli, Command as Run};
use crate::yard::YardAction;
use crate::yard::commands::write;
use crate::yard::hosts::pending as shipped;
use crate::yard::session::guard::Pending;

/// The time of every run, 2026-01-01T00:00:00Z.
const EPOCH: u64 = 1_767_225_600;

/// The variable that names the file of hooks a run plays, and that its answers are written to.
const SCRIPT: &str = "YARD_CONFORMANCE_SCRIPT";

/// A scratch repository on the branch `feat/shelf`, removed with its home as it is dropped.
pub struct World {
    root: PathBuf,
    pub git: GitScenario,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl World {
    /// A repository where nothing shows that it uses Loft.
    pub fn outside_loft() -> Self {
        let root = env::temp_dir().join(format!("yard-conformance-{}", uuid::Uuid::new_v4()));
        for dir in ["tree", "home", "plant"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        Self {
            root: root.canonicalize().unwrap(),
            git: GitScenario::clean_on("feat/shelf")
                .with_config("user.name", "Ada Reader")
                .with_config("user.email", "ada@example.com"),
        }
    }

    /// A repository that uses Loft, as the person said in git's configuration, with no Yard Log.
    pub fn new() -> Self {
        let mut world = Self::outside_loft();
        world.git = world.git.clone().with_config("loft.yard", "true");
        world
    }

    /// The same repository, with a change of each of [`BOTH`] staged and the guards at `level`.
    pub fn staged(mut self, level: &str) -> Self {
        let git = self.git.clone().with_config("loft.guards", level);
        self.git = BOTH.iter().fold(git, |git, path| git.with("M ", path));
        self
    }

    /// The same repository, with Yard Log open by the stage `id` that `host`'s `session` works
    /// in.
    pub fn working(self, host: Host, session: &str, id: &str) -> Self {
        let stage =
            json!([{"id": id, "kind": "stage", "title": id, "goal": id, "status": "active"}]);
        assert!(!self.write_stages(host, session, &stage));
        assert!(self.tree().join(".yard/feat/shelf").is_dir());
        self
    }

    /// Writes the blocks `stages` as `host`'s `session`, whose guards hear the events `host`'s
    /// own adapter holds, and gives whether a guard refused the write. A write that fails for
    /// any other reason fails the test.
    pub fn write_stages(&self, host: Host, session: &str, stages: &Value) -> bool {
        guarded(&self.write_answer(host, session, stages)).unwrap_or_else(|why| panic!("{why}"))
    }

    /// What `loft yard write` finished with as it wrote `stages` as [`Self::write_stages`] does.
    pub fn write_answer(&self, host: Host, session: &str, stages: &Value) -> Value {
        let written = self.write_arguments(host, session, stages);
        self.run(&json!({"write": written, "host": host.name()}))
    }

    /// Writes `stages` as [`Self::write_stages`] does, but as the shipped `loft` does, which
    /// knows only its own adapters' queues, and gives whether a guard refused the write.
    pub fn write_as_shipped(&self, host: Host, session: &str, stages: &Value) -> bool {
        let written = self.write_arguments(host, session, stages);
        let answer = self.run(&json!({ "write": written }));
        guarded(&answer).unwrap_or_else(|why| panic!("{why}"))
    }

    fn write_arguments(&self, host: Host, session: &str, stages: &Value) -> Vec<String> {
        let input = self.root.join("stage.json");
        fs::write(&input, stages.to_string()).unwrap();
        ["loft", "yard", "write", "--host", host.name(), "--session"]
            .into_iter()
            .chain([session, "--input", input.to_str().unwrap()])
            .map(str::to_owned)
            .collect()
    }

    /// The same repository, which holds a specification, so that its shell calls are watched for
    /// the commits they make.
    pub fn specified(self) -> Self {
        fs::create_dir_all(self.tree().join("spec")).unwrap();
        fs::write(self.tree().join("spec/loftspec.yaml"), "").unwrap();
        self
    }

    pub fn tree(&self) -> PathBuf {
        self.root.join("tree")
    }

    /// The machine's files of Yard, `~/.yard/`.
    pub fn machine(&self) -> PathBuf {
        self.root.join("home/.yard")
    }

    /// Runs `hooks`, each in `host`'s own words, and gives what it answered each with: its
    /// `reply`, or the `error` that refused it.
    pub fn hooks(&self, host: Host, hooks: &[Value]) -> Vec<Value> {
        let script = json!({"host": host.name(), "hooks": hooks});
        self.run(&script).as_array().unwrap().clone()
    }

    /// The events `host` has queued for `session`.
    pub fn events(&self, host: Host, session: &str) -> Vec<Value> {
        self.kept(host, session)["events"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    /// Everything `host` has stored of `session`; null where it stored nothing.
    pub fn kept(&self, host: Host, session: &str) -> Value {
        fs::read(host.state(&self.machine(), session))
            .map_or(Value::Null, |bytes| serde_json::from_slice(&bytes).unwrap())
    }

    /// The events the guards of a command are given as those `host`'s `session` still holds, the
    /// batch being posted first, whatever `session` is.
    pub fn pending(&self, host: Host, session: &str) -> Value {
        self.run(&json!({"pending": {"host": host.name(), "session": session}}))
    }

    /// Plays `script` in a process of this test binary, and gives its answers.
    fn run(&self, script: &Value) -> Value {
        let path = self.root.join("script.json");
        fs::write(&path, script.to_string()).unwrap();
        let mut command = Command::new(env::current_exe().unwrap());
        software_plant::real_git::forget_repository(&mut command);
        for name in [
            "PLUGIN_DATA",
            "LOFT_YARD_HOME",
            "CODEX_HOME",
            "COPILOT_HOME",
            "COPILOT_PROJECT_DIR",
        ] {
            command.env_remove(name);
        }
        Clock::fixed(EPOCH).passing().apply(&mut command);
        self.git
            .install(&self.root.join("plant"))
            .apply(&mut command);
        let home = self.root.join("home");
        let output = command
            .current_dir(self.tree())
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env(SCRIPT, &path)
            .args([&entry(), "--exact", "--ignored", "--nocapture"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && said.contains("1 passed"),
            "{said}"
        );
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap()
    }
}

/// The name libtest knows [`plays_the_hooks_of_one_host`] by.
fn entry() -> String {
    let module = module_path!();
    let within = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{within}::plays_the_hooks_of_one_host")
}

/// The process of a hook command, not a test: it plays the script its world names and leaves the
/// answers in the script's place.
#[test]
#[ignore = "the conformance scenarios run it as the process of a host's hook command"]
fn plays_the_hooks_of_one_host() {
    let Some(path) = env::var_os(SCRIPT) else {
        return;
    };
    let path = Path::new(&path);
    let script: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    if let Some(asked) = script["pending"].as_object() {
        let [host, session] = ["host", "session"].map(|field| asked[field].as_str().unwrap());
        let held = shipped(&yardlog::Agent::main_in(host, session));
        fs::write(path, json!(held).to_string()).unwrap();
        return;
    }
    let answers = script["write"].as_array().map_or_else(
        || {
            let host = Host::named(script["host"].as_str().unwrap());
            let hooks = script["hooks"].as_array().unwrap();
            let answered = |hook: &Value| match host.answer(hook.clone()) {
                Ok(reply) => json!({"reply": reply}),
                Err(error) => json!({"error": error}),
            };
            hooks.iter().map(answered).collect()
        },
        |arguments| {
            let arguments = arguments.iter().map(|argument| argument.as_str().unwrap());
            let Some(Run::Yard {
                action: YardAction::Write(args),
            }) = Cli::parse_from(arguments).command
            else {
                panic!("a script writes with `loft yard write`");
            };
            let pending = script["host"]
                .as_str()
                .map_or(shipped as Pending, |name| Host::named(name).pending());
            let finished = write::run(Path::new("."), args, pending);
            json!({
                "written": finished.code == ExitCode::SUCCESS,
                "outcome": finished.outcome,
                "errors": finished.error_kinds,
            })
        },
    );
    fs::write(path, answers.to_string()).unwrap();
}

/// Whether a guard refused the write `answer` tells of, which it did only where the write was
/// refused with guard errors alone; and why not, where the write failed otherwise.
pub fn guarded(answer: &Value) -> Result<bool, String> {
    if answer["written"] == true {
        return Ok(false);
    }
    let errors = answer["errors"].as_array().map_or(&[][..], Vec::as_slice);
    let by_guards = !errors.is_empty() && errors.iter().all(|kind| kind == "guard");
    (answer["outcome"] == "refused" && by_guards)
        .then_some(true)
        .ok_or_else(|| format!("the write failed, but no guard refused it: {answer}"))
}
