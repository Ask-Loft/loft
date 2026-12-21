//! What a provider reports of one hook, typed: who acted and where, the turn and the host's plan
//! mode, and what happened. A provider gives only what its host said, never a guess, and what the
//! host leaves open is a value of its own. An observation lasts one hook and is never stored.

use std::path::Path;

use yardlog::actor::identity::is_session_id;
use yardlog::{Agent, Time};

use super::provider::{Counters, Provider};
use crate::yard::session::consult::Word;
use crate::yard::session::uses_loft;
use crate::yard::working_tree;

/// The type a subagent goes by where its host names none and its start was not heard.
const SUBAGENT: &str = "subagent";

/// The agent a hook names, as far as its host tells.
pub enum Actor {
    /// The session's main agent, beyond doubt.
    Main,
    /// No agent, by a host that does not say which one acts in such a hook: the main agent's
    /// only while no subagent runs.
    Unstated,
    /// No agent, where only a subagent can act, as at a subagent's start.
    Unknown,
    /// A subagent, with its type where the hook gives it.
    Sub { id: String, kind: Option<String> },
}

/// Why a hook names no caller the translator takes.
#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The session is no id that can name a file.
    Session,
    /// The working directory is not absolute.
    Directory,
    /// The subagent is no id that can name a file.
    Subagent,
}

/// Where a hook happened: in a session of its provider's host, in an absolute directory, by an
/// actor. It is checked as it is made, so that nothing is read or written for an invalid one.
pub struct Scene {
    pub provider: &'static Provider,
    session: String,
    dir: String,
    actor: Actor,
}

impl Scene {
    pub fn new(
        provider: &'static Provider,
        session: &str,
        dir: &str,
        actor: Actor,
    ) -> Result<Self, Invalid> {
        if !is_session_id(session) {
            return Err(Invalid::Session);
        }
        if !Path::new(dir).is_absolute() {
            return Err(Invalid::Directory);
        }
        if matches!(&actor, Actor::Sub { id, .. } if !is_session_id(id)) {
            return Err(Invalid::Subagent);
        }
        Ok(Self {
            provider,
            session: session.to_owned(),
            dir: dir.to_owned(),
            actor,
        })
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn dir(&self) -> &str {
        &self.dir
    }

    pub const fn actor(&self) -> &Actor {
        &self.actor
    }

    /// The directory by its real path, as git names the trees a path is placed in.
    pub fn real_dir(&self) -> String {
        Path::new(&self.dir)
            .canonicalize()
            .map_or_else(|_| self.dir.clone(), |dir| dir.display().to_string())
    }

    /// Whether the actor's working tree uses Loft. Where it does not, an adapter gives no
    /// context, records nothing and judges nothing.
    pub fn uses_loft(&self) -> bool {
        uses_loft::of_agent(Path::new(&self.dir), &self.caller()).is_some()
    }

    /// Whether the actor wrote Yard Log in the worktree the scene lies in: that it works there is
    /// then known apart from the hook and from what a provider keeps of its session.
    pub fn wrote_yard_log(&self) -> bool {
        working_tree::wrote_around(&self.caller(), Path::new(&self.dir))
    }

    /// The agent the hook's own words name, a subagent whose type they leave out under the
    /// general one.
    pub fn caller(&self) -> Agent {
        match &self.actor {
            Actor::Sub { id, kind } => self.subagent(id, kind.as_deref().unwrap_or(SUBAGENT)),
            _ => self.main(),
        }
    }

    /// The agent the hook's own words name, with nothing the session keeps: none for a subagent
    /// whose type they leave out.
    pub(super) fn stated(&self) -> Option<Agent> {
        match &self.actor {
            Actor::Sub { id, kind } => kind.as_ref().map(|kind| self.subagent(id, kind)),
            _ => Some(self.main()),
        }
    }

    pub(super) fn main(&self) -> Agent {
        Agent::main_in(self.provider.host, &self.session)
    }

    pub(super) fn subagent(&self, id: &str, kind: &str) -> Agent {
        Agent::sub_in(self.provider.host, &self.session, id, kind)
    }
}

/// One hook, as its provider reports it.
pub struct Observation<'a> {
    pub scene: &'a Scene,
    /// The turn's id, by which the guards keep a turn going only once.
    pub turn: Option<&'a str>,
    /// Whether the host is in its plan mode, where the hook says so.
    pub planning: Option<bool>,
    /// When the host saw it happen, where it says; else it happened as it is translated.
    pub at: Option<Time>,
    /// Whether a guard already kept the turn going once, where the host says so as a turn would
    /// end; a host that does not leaves it to what the session remembers of the turn.
    pub kept_going: Option<bool>,
    /// Whether the guards judge it. A host's report of activity whose calls its own guard hooks
    /// judge is not judged a second time.
    pub guarded: bool,
    /// Whether its events tell what a call reads. A host that posts its calls' starts by another
    /// path leaves it to that one, and the hook the call waits for asks git nothing for it.
    pub reads: bool,
    /// The model the agent runs on, where the hook says: kept by a subagent's start and a
    /// request.
    pub model: Option<&'a str>,
    /// The usage the host reports of a turn as it ends, where it does.
    pub usage: Option<Counters>,
    pub moment: Moment<'a>,
}

impl<'a> Observation<'a> {
    /// `moment` in `scene`, which the guards judge, with nothing more said of it: a provider adds
    /// what its host says.
    pub const fn new(scene: &'a Scene, moment: Moment<'a>) -> Self {
        Self {
            scene,
            turn: None,
            planning: None,
            at: None,
            kept_going: None,
            guarded: true,
            reads: true,
            model: None,
            usage: None,
            moment,
        }
    }
}

/// What happened.
pub enum Moment<'a> {
    SessionStart,
    /// The whole session's end. A provider reports the end of one subagent as its own, even
    /// where the host calls it a session's.
    SessionEnd,
    /// The person's prompt, which starts a turn.
    TurnStart,
    /// The agent would end its turn, which a guard may keep going.
    TurnEnd,
    /// The turn was stopped from outside, which no guard holds back.
    TurnInterrupted,
    SubagentStart,
    SubagentEnd,
    Compaction,
    ToolStart(Tool<'a>, Work),
    ToolEnd(Tool<'a>, Ended),
    /// A model request ended, asking for the tools it names, with the tokens the host reported.
    Request {
        tools: Vec<&'a str>,
        counters: Counters,
    },
}

/// How a tool call ended.
#[derive(Clone, Copy)]
pub struct Ended {
    /// Whether it failed, where the host says.
    pub failed: Option<bool>,
    /// Whether it ran shell commands, the only calls whose commits are looked for.
    pub shell: bool,
}

/// A tool call by the host's name for the tool and its id for the call. A call that lacks either
/// is no activity.
#[derive(Clone, Copy)]
pub struct Tool<'a> {
    name: Option<&'a str>,
    call: Option<&'a str>,
}

impl<'a> Tool<'a> {
    /// The call of the tool `name` by its id `call`. An id that cannot tell one call from another,
    /// one that is empty or blank, counts as none, as a missing one does: no event names the call
    /// by it, and nothing is kept by it.
    pub fn new(name: Option<&'a str>, call: Option<&'a str>) -> Self {
        let call = call.filter(|call| !call.trim().is_empty());
        Self { name, call }
    }

    pub const fn name(&self) -> Option<&'a str> {
        self.name
    }

    pub const fn call(&self) -> Option<&'a str> {
        self.call
    }
}

/// What a tool call sets out to do, as far as Yard judges and classifies it.
pub enum Work {
    /// Shell commands, the directory they run from, where the host gives them another than the
    /// session's own, and the files a patch among them edits.
    Shell {
        commands: Vec<Vec<Word>>,
        from: Option<String>,
        patch: Option<Files>,
    },
    /// Files edited.
    Edit(Files),
    /// Files read or directories searched, which no guard judges.
    Read(Files),
    /// Anything else: no guard judges it.
    Other,
}

/// Files or directories, each by its path as the call names it, from the directory `from`.
pub struct Files {
    pub paths: Vec<String>,
    pub from: String,
}

impl Work {
    /// The shell commands the call runs.
    pub(super) fn commands(&self) -> &[Vec<Word>] {
        match self {
            Self::Shell { commands, .. } => commands,
            _ => &[],
        }
    }

    /// The directory the call's commands run from, in a session that works in `dir`.
    pub(super) fn runs_from<'a>(&'a self, dir: &'a str) -> &'a str {
        match self {
            Self::Shell { from, .. } => from.as_deref().unwrap_or(dir),
            _ => dir,
        }
    }

    /// The edit the call makes, where it names a file.
    pub(super) fn edit(&self) -> Option<&Files> {
        match self {
            Self::Shell { patch, .. } => patch.as_ref(),
            Self::Edit(edit) => Some(edit),
            Self::Read(_) | Self::Other => None,
        }
        .filter(|edit| !edit.paths.is_empty())
    }

    /// What a call that reads by no shell command reads, each path with the directory it is
    /// named from.
    pub(super) fn reads(&self) -> Vec<(String, String)> {
        let Self::Read(read) = self else {
            return Vec::new();
        };
        let named = read.paths.iter();
        named
            .map(|path| (path.clone(), read.from.clone()))
            .collect()
    }
}
