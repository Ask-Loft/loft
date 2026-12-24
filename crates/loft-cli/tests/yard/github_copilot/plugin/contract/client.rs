//! One session of a real client, as `session.py` runs it, and what it showed.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::{Map, Value, json};
use software_plant::real_git;

use super::super::super::{HOST, context_of};
use super::super::{
    CLI_VERSION, CODE_VERSION, DESKTOP_CLI_VERSION, DESKTOP_VERSION, LOCAL, RUNTIME_VERSION,
    from_checkout,
};
use crate::common::repo::Repo;
use crate::common::yard::ASK;
use crate::common::yard::github_copilot::{HOOK, loft_that, stand_in};
use crate::common::yard::grok_build::python;
use crate::common::{stderr, stdout, workspace};
use crate::yard::grok_build::COMMIT;

pub const BRANCH: &str = "feat/copilot-contract";

/// What the agent runs after the refused commit: the session its shell is in, as Copilot names it.
pub const NAMES_ITSELF: &str = "echo \"in=$COPILOT_AGENT_SESSION_ID\"";

/// What the person asks for.
pub const PROMPT: &str = "Commit what is staged.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    /// The Copilot CLI.
    Cli,
    /// The Copilot runtime bundled with Visual Studio Code.
    Code,
    /// The Copilot CLI that the SDK in the GitHub Copilot app is made for, as that SDK starts it.
    Desktop,
}

/// An application whose SDK runs a client's sessions.
struct Application {
    /// What `session.py` calls it.
    kind: &'static str,
    /// The variable that names it.
    variable: &'static str,
    version: &'static str,
    /// The version of the runtime its SDK runs.
    runtime: &'static str,
}

/// What one session of a client showed, in the repository it ran in.
pub struct Session {
    pub repo: Repo,
    pub seen: Value,
    /// How many commits the repository had before it.
    pub before: String,
}

/// How many commits the branch checked out in `repo` has.
pub fn commits(repo: &Repo) -> String {
    stdout(&repo.git_ok(&["rev-list", "--count", "HEAD"]))
}

/// A repository that uses Loft, with Yard Log open at its first revision, whose next commit holds
/// `spec/` and code, which the guards refuse. Its person stopped the page server, so that no session
/// leaves one running.
pub fn project() -> Repo {
    let repo = Repo::new();
    repo.git_ok(&["checkout", "--quiet", "-b", BRANCH]);
    repo.git_ok(&["config", "loft.guards", "enforce"]);
    let batch = repo.0.home().join("batch.json");
    fs::write(&batch, ASK).unwrap();
    let batch = batch.display().to_string();
    let write = ["yard", "write", "--session", "owner", "--input", &batch];
    for args in [&write[..], &["yard", "stop"]] {
        let output = repo.0.loft_under_real_git(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    }
    for path in ["spec/contract.yaml", "src/contract.rs"] {
        let file = repo.0.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
        repo.git_ok(&["add", path]);
    }
    repo
}

/// Where a person of `repo` keeps the checkout the plugin is installed from.
pub fn checkout(repo: &Repo) -> PathBuf {
    repo.0.home().canonicalize().unwrap().join("checkout")
}

/// The settings that take the plugin from the checkout of `repo`'s person.
pub fn from_its_checkout(repo: &Repo) -> Value {
    from_checkout(&checkout(repo).display().to_string())
}

/// The setting `name`, which names a real client.
fn named(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("name the client in {name}"))
}

/// The `loft` on the client's search path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loft {
    /// The one under test.
    Tested,
    /// One from before the provider, which rejects it as a usage error.
    Old,
    Missing,
}

/// What a session finds: a project, what the person set up before it, and the `loft` its hooks can run.
pub struct Setup {
    pub repo: Repo,
    /// Whether the person installed the plugin from the checkout.
    pub installed: bool,
    /// The plugin commands the person ran after that.
    pub then: &'static str,
    /// The settings the project holds, each by its file.
    pub settings: Map<String, Value>,
    pub loft: Loft,
    pub prompt: &'static str,
    /// The calls the agent makes, each a tool with its input.
    pub calls: Vec<Value>,
    /// The tokens the model says each of its requests took, where it says.
    pub usage: Option<Value>,
}

/// The call that runs `command` in the agent's shell. The model puts its session, as the briefing names
/// it, for `{SESSION}` and the submission its own write gave for `{KEY}`.
pub fn runs(command: &str) -> Value {
    json!(["bash", { "command": command }])
}

impl Setup {
    /// The project `repo` of a person who installed the plugin and did nothing more.
    pub fn of(repo: Repo) -> Self {
        Self {
            repo,
            installed: true,
            then: "",
            settings: Map::new(),
            loft: Loft::Tested,
            prompt: PROMPT,
            calls: vec![runs(COMMIT), runs(NAMES_ITSELF)],
            usage: None,
        }
    }

    /// The setup whose project holds `settings` in `file` as well.
    pub fn holding(mut self, file: &str, settings: Value) -> Self {
        self.settings.insert(file.to_owned(), settings);
        self
    }

    /// The program the hooks find, where they find one.
    fn program(&self) -> Option<PathBuf> {
        match self.loft {
            Loft::Tested => Some(env!("CARGO_BIN_EXE_loft").into()),
            Loft::Old => {
                let old = self.repo.0.home().join("old-loft");
                stand_in(&old, &loft_that("echo 'invalid value' >&2; exit 2"));
                Some(old)
            }
            Loft::Missing => None,
        }
    }
}

/// The folder of `session.py`.
pub fn python_dir() -> PathBuf {
    workspace().join("crates/loft-cli/tests/yard/github_copilot/plugin/contract")
}

impl Client {
    /// The project `repo` with the plugin on: by the project's local settings alone where the app's SDK
    /// starts the CLI, and for the others by the person's install.
    pub fn setup(self, repo: Repo) -> Setup {
        if self != Self::Desktop {
            return Setup::of(repo);
        }
        let from = from_its_checkout(&repo);
        let setup = Setup {
            installed: false,
            ..Setup::of(repo)
        };
        setup.holding(LOCAL, from)
    }

    /// A session with the plugin on, in which the agent tries the refused commit and then says which
    /// session its shell is in.
    pub fn session(self) -> Session {
        self.session_of(self.setup(project()))
    }

    /// The variable that names this client's CLI, that CLI's version, and its application.
    fn parts(self) -> (&'static str, &'static str, Option<Application>) {
        let cli = "LOFT_COPILOT_CONTRACT_BINARY";
        match self {
            Self::Cli => (cli, CLI_VERSION, None),
            Self::Code => {
                let code = Application {
                    kind: "code",
                    variable: "LOFT_COPILOT_CONTRACT_APP",
                    version: CODE_VERSION,
                    runtime: RUNTIME_VERSION,
                };
                (cli, CLI_VERSION, Some(code))
            }
            Self::Desktop => {
                let desktop = Application {
                    kind: "desktop",
                    variable: "LOFT_COPILOT_CONTRACT_DESKTOP_APP",
                    version: DESKTOP_VERSION,
                    runtime: DESKTOP_CLI_VERSION,
                };
                let cli = "LOFT_COPILOT_CONTRACT_DESKTOP_CLI";
                (cli, DESKTOP_CLI_VERSION, Some(desktop))
            }
        }
    }

    /// A session in what `setup` holds.
    pub fn session_of(self, setup: Setup) -> Session {
        let before = commits(&setup.repo);
        let then = setup.then.lines();
        let then = then.map(|line| line.strip_prefix("copilot plugin ").unwrap());
        let loft = setup.program();
        let repo = setup.repo;
        let (cli, _, application) = self.parts();
        let plan = json!({
            "loft": loft, "work": repo.0.0, "home": repo.0.home(),
            "binary": named(cli), "checkout": checkout(&repo),
            "application": application.map(|app| json!({"kind": app.kind, "path": named(app.variable)})),
            "installed": setup.installed, "then": then.collect::<Vec<_>>(),
            "settings": setup.settings, "prompt": setup.prompt, "calls": setup.calls,
            "usage": setup.usage,
        });
        let mut command = python(&repo.0.home());
        real_git::isolate(&mut command);
        let mut running = command
            .arg(python_dir().join("session.py"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = running.stdin.take().unwrap();
        input.write_all(plan.to_string().as_bytes()).unwrap();
        drop(input);
        let output = running.wait_with_output().unwrap();
        assert!(output.status.success(), "{self:?}: {}", stderr(&output));
        let seen: Value = serde_json::from_slice(&output.stdout).unwrap();
        let versions = &seen["versions"];
        assert!(self.is_pinned_to(versions), "{self:?}: {versions}");
        Session { repo, seen, before }
    }

    /// Whether `versions`, as `session.py` read them, are those the guide names. Another build calls for
    /// a review of both.
    pub fn is_pinned_to(self, versions: &Value) -> bool {
        let (_, cli_version, application) = self.parts();
        // The lines after the first are not about this build.
        let cli = versions["cli"].as_str().unwrap().lines().next();
        cli == Some(&format!("GitHub Copilot CLI {cli_version}."))
            && application.is_none_or(|application| {
                versions["application"] == application.version
                    && versions["runtime"] == application.runtime
            })
    }
}

/// The text of `message`, whether the client sent it whole or in parts.
fn text(message: &Value) -> String {
    let content = &message["content"];
    let parts = content.as_array().into_iter().flatten();
    let parts = parts.filter_map(|part| part["text"].as_str());
    content
        .as_str()
        .map_or_else(|| parts.collect(), str::to_owned)
}

/// What lies in `text` between `open` and the `close` after it.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    Some(text.split_once(open)?.1.split_once(close)?.0)
}

impl Session {
    /// What the project's settings file `file` holds after it.
    pub fn settings(&self, file: &str) -> Value {
        let kept = fs::read(self.repo.0.0.join(file)).unwrap();
        serde_json::from_slice(&kept).unwrap()
    }

    /// The text of each message of each request the model was sent in the conversation.
    pub fn requests(&self) -> Vec<Vec<String>> {
        let requests = self.seen["requests"].as_array().unwrap();
        assert!(!requests.is_empty(), "the client asked the model nothing");
        let texts = |request: &Value| request.as_array().unwrap().iter().map(text).collect();
        requests.iter().map(texts).collect()
    }

    /// The result of each command the agent ran, as the model was told it.
    pub fn results(&self) -> Vec<String> {
        let last = self.seen["requests"].as_array().unwrap().last().unwrap();
        let messages = last.as_array().unwrap().iter();
        let results = messages.filter(|message| message["role"] == "tool");
        results.map(text).collect()
    }

    /// The skills the first request lists under `name`, each by its description and its source.
    pub fn skills(&self, name: &str) -> Vec<(String, String)> {
        let first = self.requests()[0].join("\n");
        let listed = first.split("<skill>").skip(1);
        let listed = listed.filter(|skill| between(skill, "<name>", "</name>") == Some(name));
        listed
            .map(|skill| {
                let field = |field: &str| {
                    let value = between(skill, &format!("<{field}>"), &format!("</{field}>"));
                    value.unwrap_or_else(|| panic!("no {field}: {skill}"))
                };
                let described = ["&apos;", "&#39;", "&#x27;"]
                    .iter()
                    .fold(field("description").to_owned(), |text, entity| {
                        text.replace(entity, "'")
                    });
                (described, field("location").to_owned())
            })
            .collect()
    }

    /// The description of the one skill `name` the first request lists, which is the plugin's.
    pub fn skill(&self, name: &str) -> String {
        let listed = self.skills(name);
        let [(description, location)] = &listed[..] else {
            panic!("{name}: {listed:?}");
        };
        assert_eq!(location, "plugin", "{name}");
        description.clone()
    }

    /// Each run of a hook of Loft's, whatever plugin or file registered it.
    pub fn hooks(&self) -> &[Value] {
        self.seen["hooks"].as_array().unwrap()
    }

    /// The session's id, as its start's hook was given it.
    pub fn id(&self) -> &str {
        self.hook("SessionStart")["hook"]["session_id"]
            .as_str()
            .unwrap()
    }

    /// The one run of the plugin's hook for `event` whose object is one `of` them.
    fn run_of(&self, event: &str, of: impl Fn(&Value) -> bool) -> &Value {
        let hooks = self.hooks().iter();
        let runs = hooks.filter(|run| run["hook"]["hook_event_name"] == event && of(&run["hook"]));
        let [run] = runs.collect::<Vec<_>>()[..] else {
            panic!("not one {event}: {:?}", self.hooks());
        };
        run
    }

    /// The one run of the plugin's hook for `event`, of the call of `command` where it is a call's.
    pub fn hook_of(&self, event: &str, command: Option<&str>) -> &Value {
        self.run_of(event, |hook| {
            command.is_none_or(|command| hook["tool_input"]["command"] == command)
        })
    }

    pub fn hook(&self, event: &str) -> &Value {
        self.hook_of(event, None)
    }

    /// The reply of the plugin's hook for `event` of the call the agent made after `before` others.
    pub fn reply_to_call(&self, event: &str, before: usize) -> &Value {
        let id = format!("call_{before}");
        &self.run_of(event, |hook| hook["tool_use_id"] == *id)["reply"]
    }

    /// That each event reached the plugin's hook once, and no other hook of Loft's.
    pub fn check_each_event_is_told_of_once(&self) {
        for event in ["SessionStart", "UserPromptSubmit", "Stop", "SessionEnd"] {
            self.hook(event);
        }
        for command in [COMMIT, NAMES_ITSELF] {
            self.hook_of("PreToolUse", Some(command));
        }
        self.hook_of("PostToolUse", Some(NAMES_ITSELF));
        let told = self.hooks().iter().map(|run| {
            let hook = &run["hook"];
            format!("{}{}", hook["hook_event_name"], hook["tool_use_id"])
        });
        let own = HOOK.strip_prefix("loft ").unwrap();
        let commands = self.hooks().iter().all(|run| run["command"] == own);
        assert!(commands, "another hook of Loft's ran: {:?}", self.hooks());
        assert_eq!(told.collect::<BTreeSet<_>>().len(), self.hooks().len());
    }

    /// That the model's context holds one briefing: the one the start's hook gave, for its session.
    pub fn check_the_model_was_briefed_once(&self) {
        self.check_the_model_was_briefed_once_by("SessionStart");
    }

    /// That the model's context holds one briefing: the one the hook for `event` gave, for its session.
    pub fn check_the_model_was_briefed_once_by(&self, event: &str) {
        let session = self.id();
        let given = &context_of(&self.hook(event)["reply"]);
        let caller = format!("Yard caller: --host {HOST} --session={session}.");
        for request in self.requests() {
            let request = request.join("\n");
            assert_eq!(request.matches("Yard caller: --host").count(), 1);
            assert_eq!(request.matches(given).count(), 1, "{request}");
        }
        for said in [
            &caller,
            &format!("Yard Log of `{BRANCH}`"),
            "Yard Log is open, at revision 1.",
        ] {
            assert!(given.contains(said), "{given} lacks {said}");
        }
    }
}
