//! The guards over an observation (the Feature "Guard each mode"), and the two steps a hook is
//! translated in. Before a tool call that edits files or runs `git commit`, and as a main
//! agent's turn would end, a breach is judged and kept as a `guard` event of the agent. A turn
//! the guards hold open is held once, which the session's activity remembers by the turn. Before
//! a shell call that runs no commit the guard reads whole, the commit checked out is kept by the
//! call, and after it a commit made since that holds `spec/` and other files is recorded. Every
//! other call is judged too, since the pause of an Assembly holds each but those that read Yard
//! Log or resume it. What a host is told of a breach is the provider's to encode.

use std::path::Path;

use serde_json::{Map, Value, json};
use yardlog::{Agent, Time};

use super::activity::Activity;
use super::happened::named;
use super::observation::{Actor, Moment, Observation, Tool, Work};
use super::provider::event;
use super::runs::{self, Begun, Keep, Settled};
use super::{consulted, delegated};
use crate::yard::failure::Failure;
use crate::yard::now;
use crate::yard::session::consult::git_commit;
use crate::yard::session::guard::{self, Before, Call, Held, Judged, Subject, Watched};
use crate::yard::session::spec_state;

/// An observation with every fact its translation needs of the tree, git and Yard Log.
pub struct Prepared<'a> {
    observation: &'a Observation<'a>,
    /// The agent as the session knew it before its lock was taken, whom the breaches name.
    agent: Option<Agent>,
    consulted: Map<String, Value>,
    /// Whether `spec/` holds a change, as read in the tree of the agent it was read for.
    spec: Option<(Option<Agent>, bool)>,
    judged: Option<Judged>,
    before: Option<Before>,
    made: Vec<Judged>,
    begun: Option<Begun>,
    /// What the runs of the session's calls that are over came to in Yard Log.
    settled: Settled,
    /// Whether the start of its call was told of before ([`Prepared::again`]), and then whether the
    /// call has ended.
    again: Option<bool>,
}

/// What an observation comes to: the same for every provider, in no host's words but those its adapter
/// refused the call in.
pub struct Translated {
    /// The events to post, in order.
    pub events: Vec<Value>,
    /// The breach that stands, which the provider tells its host as its response asks.
    pub judged: Option<Judged>,
    /// Why the adapter refused the call, in the words it gave.
    pub refused: Option<String>,
    /// Whether the guards keep the turn going, so that nothing of it has ended.
    pub kept_going: bool,
    /// As a turn starts, the breaches told of since the last, each on a line of its own after
    /// what the agent's context already says.
    pub told: String,
}

/// Reads the facts of `observation` and judges it, against the session's activity as `seen` and
/// the events `held` gives, those its adapter has yet to post. An observation the guards do not
/// judge has only what its call consults read, and one its adapter refuses is not judged. The runs
/// of declared checks that a call starts are recorded here, and so is the T3 delegate it launches,
/// once nothing refuses it ([`Prepared::starting`]).
pub fn prepare<'a>(
    observation: &'a Observation<'a>,
    seen: &Activity,
    held: Held<'_>,
) -> Prepared<'a> {
    judge(observation, seen, held).starting(seen, None)
}

/// [`prepare`] with nothing recorded, so that it waits for no lock of Yard Log: an adapter that must
/// answer a refusal in time asks for the runs a call starts once nothing refuses it
/// ([`Prepared::starting`]).
pub fn judge<'a>(
    observation: &'a Observation<'a>,
    seen: &Activity,
    held: Held<'_>,
) -> Prepared<'a> {
    let scene = observation.scene;
    let dir = Path::new(scene.dir());
    let agent = seen.agent(scene);
    let subject = agent.as_ref().map(|agent| Subject::holding(agent, held));
    let mut prepared = Prepared {
        observation,
        agent: agent.clone(),
        consulted: Map::new(),
        spec: None,
        judged: None,
        before: None,
        made: Vec::new(),
        begun: None,
        settled: Settled::new(),
        again: None,
    };
    match &observation.moment {
        Moment::ToolStart(tool, work) => {
            let at = scene.real_dir();
            prepared.consulted = consulted::fields(work, &at, observation.reads);
            let judges = observation.guarded && observation.refused.is_none();
            if let Some(subject) = subject.filter(|_| judges) {
                let (call, watched) = call(work, &at);
                prepared.judged = call.and_then(|call| guard::judge_call(subject, dir, call));
                // The commit is kept by the call, so a call without an id has none to keep.
                let watched = watched.filter(|_| tool.call().is_some());
                prepared.before =
                    watched.and_then(|watched| guard::before(prepared.judged.as_ref(), &watched));
            }
        }
        Moment::ToolEnd(tool, ended) if observation.guarded => {
            // The agent the session knows, whose working stage may lie in another tree, though
            // the hook leaves out its type.
            let known = agent.clone().or_else(|| scene.stated());
            let changed = spec_state::changed(known.as_ref(), dir).map(|(_, changed)| changed);
            prepared.spec = changed.map(|changed| (known, changed));
            // A commit kept for a call that ran no shell, as an earlier adapter kept one for an
            // edit that names no file, says nothing of what that call did.
            let before = tool.call().filter(|_| ended.shell);
            let before = before.and_then(|call| seen.head(call));
            if let Some(subject) = subject {
                prepared.made =
                    before.map_or_else(Vec::new, |before| guard::after(subject, before));
            }
        }
        Moment::TurnEnd if observation.guarded => {
            let kept_going = observation.kept_going == Some(true);
            prepared.judged = subject
                .filter(|subject| subject.agent.is_main())
                .and_then(|subject| guard::judge_call(subject, dir, Call::TurnEnd { kept_going }));
        }
        _ => {}
    }
    prepared
}

impl Prepared<'_> {
    /// Whether the guards or the adapter refuse what is observed.
    pub fn refuses(&self) -> bool {
        self.observation.refused.is_some() || self.judged.as_ref().is_some_and(Judged::refuses)
    }

    /// Records too, as the session's activity was `seen`, the start of the runs that a shell call
    /// makes which nothing refuses, each kept by `keep` first where the adapter gives one. It
    /// also keeps the launch of a T3 delegate that such a call makes, and forgets that of a call that
    /// failed. It may wait for Yard Log, as [`Self::settling`] may.
    pub fn starting(mut self, seen: &Activity, keep: Option<Keep>) -> Self {
        delegated::follow(self.observation, self.agent.as_ref(), self.refuses());
        let judged = self.observation.guarded && !self.refuses();
        if let (Moment::ToolStart(tool, work), Some(agent), true) =
            (&self.observation.moment, &self.agent, judged)
        {
            // A call told of again while its runs are under way starts none.
            let call = tool.call().filter(|call| !seen.runs(call));
            self.begun =
                call.and_then(|call| runs::start(self.observation, agent, (call, work), keep));
        }
        self
    }

    /// The start of a call that was told of before, and that has `ended` or not: it adds only a
    /// refusal, where it is refused now, and the call's end with it, where that is still to come.
    pub fn again(mut self, ended: bool) -> Self {
        self.again = Some(ended);
        (self.before, self.begun) = (None, None);
        self
    }

    /// Records too, as the session's activity was `seen`, the end of the runs whose call the
    /// observation ends, and each end that Yard Log could not take before. It may wait for Yard
    /// Log, so an adapter asks for it under no lock of its session.
    pub fn settling(mut self, seen: &Activity) -> Self {
        self.settled = seen.settle_runs(self.observation);
        self
    }

    /// The agent whose activity the observation is, by the session's `activity` under the
    /// adapter's lock. The agents that run may have changed since the facts were read, so a hook
    /// that names none is the main agent's only where it was the main agent's then as well.
    pub fn agent(&self, activity: &Activity) -> Option<Agent> {
        let scene = self.observation.scene;
        let unstated = matches!(scene.actor(), Actor::Unstated);
        let now = activity.agent(scene);
        now.filter(|now| !unstated || self.agent.as_ref() == Some(now))
    }

    /// Translates the observation into the session's `activity`, under the adapter's lock.
    pub fn translate(mut self, activity: &mut Activity) -> Result<Translated, Failure> {
        let observation = self.observation;
        let at = match observation.at {
            Some(at) => at,
            None => now()?,
        };
        let agent = self.agent(activity);
        if agent.is_none() && matches!(observation.scene.actor(), Actor::Unstated) {
            // The facts were read and judged as an agent the hook may not be.
            (self.judged, self.before, self.begun) = (None, None, None);
            self.made.clear();
        }
        // The answer was read in the tree of the agent known then, which is another's tree where
        // the agent the hook turns out to be differs.
        let spec = self.spec.take().filter(|(read_for, _)| *read_for == agent);
        let spec = spec.map(|(_, changed)| changed);
        activity.track(observation.scene, &observation.moment);
        let judged = self
            .judged
            .take()
            .filter(|judged| activity.stands(observation, judged));
        let refused = observation.refused.is_some() || judged.as_ref().is_some_and(Judged::refuses);
        let kept_going = refused && matches!(observation.moment, Moment::TurnEnd);
        let news = judged.as_ref().filter(|_| refused || self.again.is_none());
        let mut breaches = self.breaches(news, at);
        if let (Moment::ToolStart(tool, _), Some(agent)) = (&observation.moment, &agent) {
            let started = (agent, observation.turn);
            activity.starts_unnamed(started, (*tool, &self.consulted), refused);
            if refused && self.again != Some(true) {
                // The synthetic end closes activity for a call that never ran.
                self.consulted.remove("shellWork");
                breaches.extend(refused_end(observation, agent, *tool, at));
            }
        }
        let acting = agent.as_ref().filter(|_| self.again.is_none());
        let mut happened = acting.map_or_else(Vec::new, |agent| {
            let seen = (observation, agent, at);
            activity.events(seen, &self.consulted, spec, kept_going)
        });
        happened.extend(activity.run(&observation.moment, self.begun.take(), self.settled));
        activity.watch(&observation.moment, self.before);
        let told = match observation.moment {
            Moment::TurnStart => activity.retell(),
            _ => String::new(),
        };
        let (first, then) = if kept_going {
            (breaches, happened)
        } else {
            (happened, breaches)
        };
        let mut events: Vec<Value> = first.into_iter().chain(then).collect();
        activity.describe(&mut events, observation.scene);
        Ok(Translated {
            events,
            judged,
            refused: observation.refused.clone(),
            kept_going,
            told,
        })
    }

    /// The `guard` events at `at` of the commits a watched shell call made, and of the breach
    /// that stands.
    fn breaches(&self, judged: Option<&Judged>, at: Time) -> Vec<Value> {
        let Some(agent) = &self.agent else {
            return Vec::new();
        };
        let dir = Path::new(self.observation.scene.dir());
        self.made
            .iter()
            .chain(judged)
            .map(|judged| judged.event(agent, dir, at))
            .collect()
    }
}

/// The failed end of a tool call that is refused: a host runs no hook after a call denied before
/// it ran, which would leave it under way and its edit's move to `spec` standing.
fn refused_end(observation: &Observation, agent: &Agent, tool: Tool, at: Time) -> Option<Value> {
    let dir = observation.scene.dir();
    let mut ended = event("tool.end", agent, dir, observation.turn, at);
    named(&mut ended, tool)?;
    ended["failed"] = json!(true);
    Some(ended)
}

/// What a tool call's `work` starts, in a session that works in the real directory `dir`, for the
/// guards: an edit of the files it names, a `git commit` it runs, or any other call but one that
/// only reads Yard Log or resumes the Assembly; and for a shell call that edits no file, the
/// directory to watch, that of its commit or the one it runs from.
fn call(work: &Work, dir: &str) -> (Option<Call>, Option<Watched>) {
    if let Some(edit) = work.edit() {
        let from = Path::new(&edit.from);
        let paths = edit.paths.iter().map(|path| from.join(path)).collect();
        return (Some(Call::Edit(paths)), None);
    }
    match work {
        Work::Shell { commands, .. } => {
            let from = work.runs_from(dir);
            let commit = git_commit(commands, from);
            let (call, watched) = guard::shell_call(commit, commands, Path::new(from));
            (call, Some(watched))
        }
        Work::Yard => (None, None),
        Work::Edit(_) | Work::Read(_) | Work::Other => (Some(Call::Tool), None),
    }
}
