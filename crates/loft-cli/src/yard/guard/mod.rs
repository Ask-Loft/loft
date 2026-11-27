//! The guards where an agent acts (the Features "Guard each mode" and "Choose how strictly the
//! guards act"): the hooks and `loft yard write` hand an action of an agent to [`judge`], which
//! reads the agent's mode from its session's event log and the facts from Yard Log, the tree and
//! git, asks `yardlog::guards` which rule the action breaks, and gives the breach with what the
//! repository's level makes of it. A guard acts only on a branch whose Yard Log is open, and
//! never on facts it could not read.

mod facts;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use yardlog::guards::{self, Action, Breach, Facts, File, Level, Response, Rule};
use yardlog::modes::{Mode, Modes};
use yardlog::{Agent, Time, YardLog, identity};
use yardlog_store::home::Home;
use yardlog_store::store::Held;

use super::args::{Beyond, DEFAULT_PORT};
use super::branch::Branch;
use super::event;
use super::totals;

pub use facts::level;

/// A breach of a rule and what the guard does with it.
pub struct Judged {
    pub breach: Breach,
    pub response: Response,
    pub level: Level,
}

impl Judged {
    /// The `guard` event of the breach, of `agent` in `dir` at `at`: its rule, the agent's mode,
    /// what the guard did and at which level, and the breach in words.
    pub fn event(&self, agent: &Agent, dir: &Path, at: Time) -> Value {
        let mut event = event::agent_event(agent, &dir.display().to_string(), "guard", at);
        event["rule"] = json!(self.breach.rule.name());
        event["mode"] = json!(self.breach.mode.name());
        event["response"] = json!(self.response.name());
        event["level"] = json!(self.level.name());
        event["message"] = json!(self.breach.message());
        event
    }
}

/// The branch's open Yard Log for the worktree that holds `dir`, and that worktree's top.
pub fn open_log(dir: &Path) -> Option<(YardLog, PathBuf)> {
    let branch = Branch::locate(dir, Beyond { port: DEFAULT_PORT }).ok()?;
    let held = branch.store.read().ok()?;
    let Held::Log(log) = held else {
        return None;
    };
    (log.root.closed.is_none()).then(|| (*log, branch.place().tree.clone()))
}

/// The breach of the rule that `action` of `agent` breaks, in the worktree whose top is `root`
/// and whose open Yard Log is `log`, with what the repository's level makes of it; none where it
/// breaks none.
pub fn judge(
    home: Option<&Home>,
    agent: &Agent,
    place: (&YardLog, &Path),
    action: &Action,
) -> Option<Judged> {
    judge_with(home, agent, place, action, |_| {})
}

/// As [`judge`], with the facts read changed by `adjust` first, as a write that holds a view of
/// its own changes them.
pub fn judge_with(
    home: Option<&Home>,
    agent: &Agent,
    (log, root): (&YardLog, &Path),
    action: &Action,
    adjust: impl FnOnce(&mut Facts),
) -> Option<Judged> {
    let replayed = home.map_or(UNHEARD, |home| replay(home, agent, log));
    let checks = matches!(action, Action::Commit(files)
        if files.iter().any(|file| file.place() == guards::Place::Spec));
    let mut facts = Facts {
        gate: facts::gate(log, root, checks),
        plans: facts::plans(log, agent, replayed.warned_in_stage),
    };
    adjust(&mut facts);
    let breach = guards::judge(replayed.mode, action, facts)?;
    let (level, _) = level(root);
    Some(Judged {
        response: level.respond(&breach),
        breach,
        level,
    })
}

/// What a session's event log tells a guard of an agent.
struct Replayed {
    mode: Mode,
    warned_in_stage: bool,
}

/// An agent of whom no event log tells anything: in `build`, and warned of nothing.
const UNHEARD: Replayed = Replayed {
    mode: Mode::Build,
    warned_in_stage: false,
};

/// The mode `agent` is in, as its session's event log gives it, and whether it was warned of a
/// build with no approved plan in its working stage of `log`.
fn replay(home: &Home, agent: &Agent, log: &YardLog) -> Replayed {
    let key = identity::session_key(&agent.host, &agent.session);
    let stage = log
        .working_stage(agent, None)
        .map(|stage| stage.to_string());
    let mut modes = Modes::default();
    let mut warned_in_stage = false;
    totals::replay(home, &key, |logged| {
        let event = &logged.event;
        if let Some(input) = super::modes::input(event) {
            modes.apply(&event.agent(), input, event.at);
        }
        warned_in_stage |= event.kind == "guard"
            && event.posted["rule"] == Rule::BuildWithoutPlan.name()
            && event.agent() == *agent
            && stage.is_some()
            && logged.stage == stage.as_deref();
    });
    Replayed {
        mode: modes.mode(agent),
        warned_in_stage,
    }
}

/// The file at `path`, placed against the tree whose top is `root`, both by their real paths:
/// a file not yet written by the real path of its nearest directory that is.
pub fn file_at(root: &Path, path: &Path) -> File {
    File::at(&real(root), &real(path))
}

/// `path` with its nearest part that exists resolved on disk, and the rest kept as written.
fn real(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(resolved) = base.canonicalize() {
            let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
            return resolved.join(rest);
        }
    }
    path.to_owned()
}
