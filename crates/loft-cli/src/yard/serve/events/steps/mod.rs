//! The steps of each task of an Assembly (the Feature "See the steps of a task"): the study before
//! its first change, each stretch of changes and each stretch of checks, worked out from a
//! session's events as its totals are counted, and again from its event log as the page server
//! rebuilds the session. Each model request made for a task is kept as a [`Turn`] with what it
//! did: the tools it called, whether one edited a file and the checks it ran. `told` then joins
//! each agent's turns into steps as a page asks for them.
//!
//! A host tells of a tool call's start and of a shell command's programs just before or just
//! after the request that asked for them, so each is matched with the tools a request names.

mod told;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use yardlog::Time;
use yardlog::session::usage::Counts;

use crate::yard::home_json::strings;
use crate::yard::session::event::{Event, Who};

pub use told::{Asked, Told};

/// The build and test programs whose run is a check, by the name of their file.
const CHECKERS: &[&str] = &[
    "ant",
    "bazel",
    "biome",
    "black",
    "bun",
    "cargo",
    "cmake",
    "ctest",
    "cypress",
    "deno",
    "dotnet",
    "eslint",
    "go",
    "gradle",
    "gradlew",
    "jest",
    "just",
    "make",
    "mocha",
    "mvn",
    "mvnw",
    "mypy",
    "ninja",
    "npm",
    "npx",
    "nox",
    "nx",
    "phpunit",
    "playwright",
    "pnpm",
    "prettier",
    "pytest",
    "rake",
    "rspec",
    "ruff",
    "sbt",
    "swift",
    "tox",
    "tsc",
    "turbo",
    "vitest",
    "xcodebuild",
    "yarn",
];

/// The `loft` subcommands that check the specification.
const LOFT_CHECKS: &[&str] = &["check", "verify"];

/// The tools that hold a request until the person answers.
const WAITING: &[&str] = &["AskUserQuestion", "ExitPlanMode", "request_user_input"];

/// Whether the tool named `tool` waits for the person.
fn waits(tool: &str) -> bool {
    WAITING.contains(&tool) || tool.ends_with("yard_wait")
}

/// The program `program` runs, where it is one that checks: a path's last part.
fn checker(program: &str) -> Option<&str> {
    let name = program.rsplit('/').next().unwrap_or(program);
    CHECKERS.contains(&name).then_some(name)
}

/// What one tool call did, as its start or its shell command says it.
#[derive(Debug, Clone, Default)]
struct Did {
    edits: bool,
    checks: bool,
    programs: BTreeSet<String>,
}

impl Did {
    /// What the tool call whose start is `event` does.
    fn started(event: &Event) -> Self {
        let edits = event.posted["edits"]
            .as_array()
            .is_some_and(|classes| !classes.is_empty());
        let checks = (event.loft().iter()).any(|run| LOFT_CHECKS.contains(&run.as_str()));
        Self {
            edits,
            checks,
            programs: BTreeSet::new(),
        }
    }

    /// What the shell command of the `shell` event `event` ran that checks.
    fn ran(event: &Event) -> Self {
        let programs: BTreeSet<String> = (event.programs().iter())
            .filter_map(|program| checker(program))
            .map(str::to_owned)
            .collect();
        Self {
            edits: false,
            checks: !programs.is_empty(),
            programs,
        }
    }

    fn add(&mut self, other: Self) {
        self.edits |= other.edits;
        self.checks |= other.checks;
        self.programs.extend(other.programs);
    }
}

/// One model request, or a compaction, made for a task, with what its tools did.
#[derive(Debug, Clone)]
struct Turn {
    who: Who,
    /// Since when its agent worked on it: the end of what it did before, or its turn's start.
    from: Time,
    /// When the request ended.
    at: Time,
    /// When the last of the tools it called ended, or the request where it called none.
    until: Time,
    tokens: Counts,
    compaction: bool,
    tools: Vec<String>,
    did: Did,
}

/// Where a turn is kept: its task and its place among that task's.
type Kept = (String, usize);

/// What an agent's next events are matched with.
#[derive(Debug, Default)]
struct Pace {
    /// Its last request, where it was made for a task.
    last: Option<Kept>,
    /// The tools its last request named whose start has not come.
    asked: Vec<String>,
    /// The shell commands its last request asked for whose programs have not come.
    shells: usize,
    /// The calls that started before the request that asked for them, by their tools.
    early: Vec<(String, Did)>,
    /// The programs told before the request that asked for their command.
    early_shells: Vec<Did>,
    /// The calls under way that wait for the person, by their ids.
    waiting: BTreeSet<String>,
    /// Since when the agent works on what comes next.
    free: Option<Time>,
}

/// The turns a session's agents made for each task, by the task's key, and where each agent is.
#[derive(Debug, Default)]
pub struct Steps {
    turns: BTreeMap<String, Vec<Turn>>,
    paces: HashMap<Who, Pace>,
}

/// The name of the tool a shell command is called through.
fn is_shell(tool: &str) -> bool {
    matches!(tool, "Bash" | "shell" | "exec_command" | "local_shell")
}

impl Steps {
    /// Takes `event` in, made for the task `task` where its agent had one active.
    pub fn take(&mut self, event: &Event, task: Option<&str>) {
        match event.kind.as_str() {
            "turn.start" | "subagent.start" => {
                let pace = self.paces.entry(event.who.clone()).or_default();
                pace.free = Some(event.at);
            }
            "turn.end" => {
                if let Some(pace) = self.paces.get_mut(&event.who) {
                    pace.free = None;
                }
            }
            "subagent.end" => {
                self.paces.remove(&event.who);
            }
            "tool.start" => self.started(event),
            "tool.end" => self.ended(event),
            "shell" => self.ran(event),
            "request" => self.requested(event, task),
            "compaction" => self.compacted(event, task),
            _ => {}
        }
    }

    /// The turns its agents made for the task whose key is `task`, in the order they were told.
    fn made_for(&self, task: &str) -> &[Turn] {
        self.turns.get(task).map_or(&[], Vec::as_slice)
    }

    /// Adds `did` to the turn kept at `at`, where it was made for a task.
    fn add(&mut self, at: Option<&Kept>, did: Did) {
        if let Some(turn) = at.and_then(|(task, place)| self.turns.get_mut(task)?.get_mut(*place)) {
            turn.did.add(did);
        }
    }

    fn started(&mut self, event: &Event) {
        let tool = event.posted["tool"].as_str().unwrap_or_default();
        let did = Did::started(event);
        let pace = self.paces.entry(event.who.clone()).or_default();
        if let (true, Some(call)) = (waits(tool), event.call()) {
            pace.waiting.insert(call.to_owned());
        }
        if let Some(place) = pace.asked.iter().position(|asked| asked == tool) {
            pace.asked.swap_remove(place);
            let last = pace.last.clone();
            self.add(last.as_ref(), did);
        } else {
            pace.early.push((tool.to_owned(), did));
        }
    }

    fn ran(&mut self, event: &Event) {
        let did = Did::ran(event);
        let pace = self.paces.entry(event.who.clone()).or_default();
        if pace.shells > 0 {
            pace.shells -= 1;
            let last = pace.last.clone();
            self.add(last.as_ref(), did);
        } else {
            pace.early_shells.push(did);
        }
    }

    fn ended(&mut self, event: &Event) {
        let Some(pace) = self.paces.get_mut(&event.who) else {
            return;
        };
        pace.free = Some(event.at);
        if event.call().is_some_and(|call| pace.waiting.remove(call)) {
            return;
        }
        let last = pace.last.clone();
        let turn = last.and_then(|(task, place)| self.turns.get_mut(&task)?.get_mut(place));
        if let Some(turn) = turn {
            turn.until = turn.until.max(event.at);
        }
    }

    fn requested(&mut self, event: &Event, task: Option<&str>) {
        let tools = strings(&event.posted["tools"]);
        let pace = self.paces.entry(event.who.clone()).or_default();
        let mut did = Did::default();
        let mut asked = tools.clone();
        for (tool, early) in std::mem::take(&mut pace.early) {
            if let Some(place) = asked.iter().position(|each| *each == tool) {
                asked.swap_remove(place);
            }
            did.add(early);
        }
        let told = std::mem::take(&mut pace.early_shells);
        pace.shells =
            (tools.iter().filter(|tool| is_shell(tool)).count()).saturating_sub(told.len());
        for early in told {
            did.add(early);
        }
        pace.asked = asked;
        let from = pace.free.unwrap_or(event.at).min(event.at);
        pace.free = Some(event.at);
        pace.last = task.map(|task| {
            let turns = self.turns.entry(task.to_owned()).or_default();
            turns.push(Turn {
                who: event.who.clone(),
                from,
                at: event.at,
                until: event.at,
                tokens: event.tokens().unwrap_or_else(Counts::unreported),
                compaction: false,
                tools,
                did,
            });
            (task.to_owned(), turns.len() - 1)
        });
    }

    /// Keeps a compaction's own request, which counts as the main agent's, where it reports its
    /// tokens.
    fn compacted(&mut self, event: &Event, task: Option<&str>) {
        let (Some(task), Some(tokens)) = (task, event.tokens()) else {
            return;
        };
        self.turns.entry(task.to_owned()).or_default().push(Turn {
            who: Who::Main,
            from: event.at,
            at: event.at,
            until: event.at,
            tokens,
            compaction: true,
            tools: Vec::new(),
            did: Did::default(),
        });
    }
}

#[cfg(test)]
mod tests;
