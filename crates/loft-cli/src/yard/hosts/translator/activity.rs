//! What a session's activity comes to across its hooks, kept by its adapter between them, and the
//! sequence of events each observation adds to it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use yardlog::strictness::Response;
use yardlog::{Agent, Time};

use super::observation::{Actor, Group, Moment, Observation, Scene, Tool};
use super::provider::event;
use super::runs::{self, Begun, Runs, Settled, Started};
use crate::yard::session::event::names_spec;
use crate::yard::session::guard::{Before, Judged};
use crate::yard::session::spec_state;

/// The most breaches told at a turn's end that a session keeps for the next prompt.
const TOLD: usize = 8;

/// The most shell calls whose commit a session keeps at once.
pub const WATCHED: usize = 64;

/// What the translator keeps of a session. The adapter stores it beside its own state, under its
/// own lock, and reads no meaning into it beyond the agents that run.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    /// Whether the host was last seen in its plan mode.
    planning: Option<bool>,
    /// The type of each subagent that runs, by its id.
    subagents: BTreeMap<String, String>,
    /// The subagents that run whose start gave no type, by their ids.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    untyped: BTreeSet<String>,
    /// Each agent's last answer from git, by its agent id or `main`: whether `spec/` held a
    /// change.
    spec: BTreeMap<String, bool>,
    /// The agents, by the same keys, whose edit under `spec/` was told of since their last
    /// answer: git's answer that `spec/` is clean is then news whatever it answered before.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    spec_edited: BTreeSet<String>,
    /// The agents, by the same keys, whose edit under `spec/` started unrefused in a call the
    /// host does not name whole, so that no event could tell of it as it started, each with the
    /// turn it started in, where the host names one. No edit outlasts its turn: a host may never
    /// tell of the end of one the person rejects. An earlier `loft` kept the agents alone, as
    /// `unnamed_spec_edits`, which is not read.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    unnamed_edits: BTreeMap<String, Option<String>>,
    /// Whether an event of the session carried the adapter's descriptor yet.
    described: bool,
    /// The turn the guards kept going once, so that its next end goes through.
    kept_turn: Option<String>,
    /// The breaches the guards told of as a turn ended, kept for the next prompt, for a host that
    /// cannot hand them to the model as the turn ends.
    told: Vec<String>,
    /// What was kept before each watched shell call, by the call, oldest first.
    heads: Vec<(String, Before)>,
    /// The runs of declared checks that are under way.
    runs: Runs,
}

impl Activity {
    /// The agent that acts in `scene`, as the session knows it: none where the host leaves open
    /// which of the agents that run it was, or the type of a subagent whose start was not heard.
    pub fn agent(&self, scene: &Scene) -> Option<Agent> {
        match scene.actor() {
            Actor::Main => Some(scene.main()),
            Actor::Unstated => (!self.runs_subagents()).then(|| scene.main()),
            Actor::Unknown => None,
            Actor::Sub { id, kind } => {
                let kind = kind.as_ref().or_else(|| self.subagents.get(id))?;
                Some(scene.subagent(id, kind))
            }
        }
    }

    /// Whether any subagent runs, so that a hook that names no agent may be its.
    pub fn runs_subagents(&self) -> bool {
        !self.subagents.is_empty() || !self.untyped.is_empty()
    }

    /// Keeps which subagents run after `moment`: one that starts, with its type where its start
    /// gives one, or fewer once one or the whole session ends.
    pub fn track(&mut self, scene: &Scene, moment: &Moment) {
        match (moment, scene.actor()) {
            (Moment::SubagentStart, Actor::Sub { id, kind }) => match kind {
                Some(kind) => {
                    self.untyped.remove(id);
                    self.subagents.insert(id.clone(), kind.clone());
                }
                None if !self.subagents.contains_key(id) => {
                    self.untyped.insert(id.clone());
                }
                None => {}
            },
            (Moment::SubagentEnd, Actor::Sub { id, .. }) => {
                self.subagents.remove(id);
                self.untyped.remove(id);
                self.unnamed_edits.remove(id);
                self.spec_edited.remove(id);
            }
            (Moment::SessionEnd, _) => {
                self.subagents.clear();
                self.untyped.clear();
                self.unnamed_edits.clear();
                self.spec_edited.clear();
                self.runs.clear();
            }
            _ => {}
        }
    }

    /// The events `observation` of `agent` at `at` adds: a change of the host's plan mode, what
    /// happened, with what the call `consulted`, and the agent's answer `spec`, whether `spec/`
    /// holds a change, where it is news. A turn `kept_going` has not ended. The answer is given
    /// even after a call the host does not name whole, of which nothing else is told, since git
    /// read it.
    pub(super) fn events(
        &mut self,
        (observation, agent, at): (&Observation, &Agent, Time),
        consulted: &Map<String, Value>,
        spec: Option<bool>,
        kept_going: bool,
    ) -> Vec<Value> {
        let base = |kind| event(kind, agent, observation.scene.dir(), observation.turn, at);
        let mut events: Vec<Value> = self
            .plan_change(observation, agent)
            .map(base)
            .into_iter()
            .collect();
        let happened = kind(&observation.moment, agent)
            .filter(|_| !kept_going)
            .and_then(|kind| detailed(base(kind), observation, consulted));
        if let Some(happened) = happened {
            if edits_spec(consulted) {
                self.spec_edited.insert(within(agent));
            }
            events.push(happened);
        } else if let Some(moved) = self.unnamed_spec_edit(observation, agent, spec) {
            self.spec_edited.insert(within(agent));
            let mut edit = base("tool.start");
            for (name, value) in moved {
                edit[name] = value;
            }
            events.push(edit);
        }
        if !kept_going {
            self.bound_unnamed(observation, agent);
        }
        if let Some(changed) = spec.filter(|changed| self.answered(agent, *changed)) {
            let mut answer = base("spec.state");
            answer["changed"] = json!(changed);
            events.push(answer);
        }
        events
    }

    /// Gives the session's first event and each turn's start among `events`, which are every event
    /// a hook comes to in the order they are posted, the descriptor of the adapter in `scene`.
    pub(super) fn describe(&mut self, events: &mut [Value], scene: &Scene) {
        for event in events {
            if event["kind"] == "turn.start" || !self.described {
                event["adapter"] = scene.provider.descriptor();
                self.described = true;
            }
        }
    }

    /// Keeps that the tool call `tool` of `agent`, which the host does not name whole and starts what
    /// it `consulted` in `turn`, edits `spec/`, where no guard `refused` it.
    pub(super) fn starts_unnamed(
        &mut self,
        (agent, turn): (&Agent, Option<&str>),
        (tool, consulted): (Tool, &Map<String, Value>),
        refused: bool,
    ) {
        if tool.call().is_none() && edits_spec(consulted) && !refused {
            let turn = turn.map(str::to_owned);
            self.unnamed_edits.insert(within(agent), turn);
        }
    }

    /// Forgets `agent`'s unnamed edit where `observation` shows that the turn it started in is over:
    /// that turn's end, or the start of another, since a host may tell of an interrupted turn by
    /// nothing else. The late end of an earlier turn, and a prompt within the turn, leave it.
    fn bound_unnamed(&mut self, observation: &Observation, agent: &Agent) {
        let turn = observation.turn;
        self.take_unnamed(agent, |started| match observation.moment {
            Moment::TurnEnd | Moment::TurnInterrupted => may_be_one(started, turn),
            Moment::TurnStart => turn.is_none() || started != turn,
            _ => false,
        });
    }

    /// Forgets `agent`'s unnamed edit where `ends` says so of the turn it started in, and gives
    /// whether there was one to forget.
    fn take_unnamed(&mut self, agent: &Agent, ends: impl FnOnce(Option<&str>) -> bool) -> bool {
        let agent = within(agent);
        let started = self.unnamed_edits.get(&agent);
        let over = started.is_some_and(|turn| ends(turn.as_deref()));
        if over {
            self.unnamed_edits.remove(&agent);
        }
        over
    }

    /// What tells of `agent`'s unnamed edit under `spec/` as a call `observation` ends that the
    /// host does not name whole either: the tool and the edit, where the call did not fail and git
    /// finds `spec/` changed as it ends (`spec`), so that the agent is in `spec` mode only once its
    /// edit is known to have been made. Which unnamed call ended no event can say, so none names a
    /// call.
    fn unnamed_spec_edit(
        &mut self,
        observation: &Observation,
        agent: &Agent,
        spec: Option<bool>,
    ) -> Option<Map<String, Value>> {
        let Moment::ToolEnd(tool, ended) = observation.moment else {
            return None;
        };
        let turn = observation.turn;
        let started = self.take_unnamed(agent, |started| may_be_one(started, turn));
        let made = ended.failed != Some(true) && spec == Some(true);
        if !started || tool.call().is_some() || !made {
            return None;
        }
        let mut moved = Map::new();
        if let Some(name) = tool.name() {
            moved.insert("tool".to_owned(), json!(name));
        }
        moved.insert("edits".to_owned(), json!(["spec"]));
        Some(moved)
    }

    /// Whether `judged` stands as `observation` ends a turn: one that refuses the end does only
    /// once in the turn, which is remembered, and one only told of is kept for the next prompt.
    /// A tool call's breach always stands.
    pub(super) fn stands(&mut self, observation: &Observation, judged: &Judged) -> bool {
        if !matches!(observation.moment, Moment::TurnEnd) {
            return true;
        }
        match judged.response() {
            // The host says whether the turn went on once already, and the guards judged by it.
            Response::Refuse if observation.kept_going.is_some() => true,
            Response::Refuse => {
                let turn = observation.turn.unwrap_or_default();
                let again = self.kept_turn.as_deref() == Some(turn);
                self.kept_turn = Some(turn.to_owned());
                !again
            }
            Response::Tell => {
                self.told.push(judged.breach.message());
                let over = self.told.len().saturating_sub(TOLD);
                self.told.drain(..over);
                true
            }
            Response::Record => true,
        }
    }

    /// Keeps `before` for the shell call `call`, which an earlier adapter watched, where the
    /// session watches no such call itself.
    pub fn adopt(&mut self, call: &str, before: Before) {
        if self.head(call).is_none() {
            self.heads.insert(0, (call.to_owned(), before));
        }
    }

    /// What was kept before the watched shell call `call`.
    pub(super) fn head(&self, call: &str) -> Option<&Before> {
        let mut heads = self.heads.iter();
        heads.find(|(kept, _)| kept == call).map(|(_, head)| head)
    }

    /// Keeps the commit checked out before a watched shell call, and forgets it as the call ends.
    pub(super) fn watch(&mut self, moment: &Moment, before: Option<Before>) {
        match (moment, before) {
            (Moment::ToolStart(tool, _), Some(before)) => {
                let Some(call) = tool.call() else { return };
                self.heads.retain(|(kept, _)| kept != call);
                self.heads.push(((*call).to_owned(), before));
                let over = self.heads.len().saturating_sub(WATCHED);
                self.heads.drain(..over);
            }
            (Moment::ToolEnd(tool, _), _) => {
                self.heads
                    .retain(|(kept, _)| Some(kept.as_str()) != tool.call());
            }
            _ => {}
        }
    }

    /// Whether runs of declared checks that `call` started are under way.
    pub(super) fn runs(&self, call: &str) -> bool {
        self.runs.of(call).is_some()
    }

    /// Keeps the runs that `call` is about to start, and gives whether none of its were kept yet.
    pub fn keep_runs(&mut self, call: &str, runs: &Started) -> bool {
        self.runs.keep_first(call, runs)
    }

    /// Forgets the calls that have yet to end, whose ids are other calls' from now on.
    pub fn forget_calls(&mut self) {
        self.heads.clear();
        self.runs.part();
    }

    /// Records the end of the runs whose call `observation` ends, and of those whose end waits.
    pub fn settle_runs(&self, observation: &Observation) -> Settled {
        let scene = observation.scene;
        // Which runs an end is of, and so whose, its call says, though the hook leaves its agent
        // open.
        let agent = self.agent(scene).unwrap_or_else(|| scene.main());
        runs::settle(observation, &agent, &self.runs)
    }

    /// Keeps the runs of the shell call `call` that an earlier `loft` kept, by their keys.
    pub fn adopt_runs(&mut self, call: &str, runs: Vec<String>) {
        self.runs.adopt(call, runs);
    }

    /// Keeps the runs the shell call that starts as `moment` has `begun`, and what others `settled`
    /// to: gives the event of a call that runs no declared check of its Assembly.
    pub(super) fn run(
        &mut self,
        moment: &Moment,
        begun: Option<Begun>,
        settled: Settled,
    ) -> Option<Value> {
        self.runs.settle(settled);
        match (moment, begun?) {
            (_, Begun::Unchecked(shell)) => return Some(shell),
            (Moment::ToolStart(tool, _), Begun::Runs(started)) => {
                self.runs.keep(tool.call()?, started);
            }
            _ => {}
        }
        None
    }

    /// The breaches told of since the last prompt, each opening a line, forgotten once retold.
    pub(super) fn retell(&mut self) -> String {
        let told = self.told.drain(..);
        told.fold(String::new(), |text, breach| format!("{text}\n{breach}"))
    }

    /// The kind of the event that tells a change of the host's plan mode, which is the main
    /// agent's: none for a session first seen outside it.
    fn plan_change(&mut self, observation: &Observation, agent: &Agent) -> Option<&'static str> {
        let planning = observation.planning.filter(|_| agent.is_main())?;
        let was = self.planning.replace(planning);
        (was.unwrap_or(false) != planning).then_some(if planning {
            "plan.start"
        } else {
            "plan.end"
        })
    }

    /// Whether `changed`, git's answer whether `spec/` holds a change, is news of `agent`: its
    /// first, one that differs from its last, which it replaces, or a clean one after an edit
    /// under `spec/`, which moved the agent to `spec`.
    fn answered(&mut self, agent: &Agent, changed: bool) -> bool {
        let edited = self.spec_edited.remove(&within(agent));
        let was = self.spec.insert(within(agent), changed);
        spec_state::news(was, changed, edited)
    }
}

/// The key of `agent`'s answer: its subagent's id, or `main`.
fn within(agent: &Agent) -> String {
    agent
        .subagent
        .as_ref()
        .map_or_else(|| "main".to_owned(), |sub| sub.id.clone())
}

/// Whether two turns may be one: neither is told apart from the other by its id.
fn may_be_one(turn: Option<&str>, other: Option<&str>) -> bool {
    turn.zip(other).is_none_or(|(turn, other)| turn == other)
}

/// The kind of the event `moment` of `agent` makes, where it makes one.
fn kind(moment: &Moment, agent: &Agent) -> Option<&'static str> {
    Some(match moment {
        Moment::TurnStart => "turn.start",
        Moment::TurnEnd | Moment::TurnInterrupted => "turn.end",
        Moment::SubagentStart if !agent.is_main() => "subagent.start",
        Moment::SubagentEnd if !agent.is_main() => "subagent.end",
        Moment::Compaction => "compaction",
        Moment::ToolStart(..) => "tool.start",
        Moment::ToolEnd(..) => "tool.end",
        Moment::Request(_) => "request",
        _ => return None,
    })
}

/// `event` with what `observation` adds to it: a tool call's tool and id and, for a start, what
/// it `consulted` or, for an end, whether it failed, none for a call the host does not name
/// whole; a request's id, tools, tokens and service; the usage reported of a turn as it ends, which its
/// requests already count; and the model a subagent's start or a request names.
fn detailed(
    mut event: Value,
    observation: &Observation,
    consulted: &Map<String, Value>,
) -> Option<Value> {
    let moment = &observation.moment;
    let modeled = matches!(moment, Moment::SubagentStart | Moment::Request(_));
    if let (true, Some(model)) = (modeled, observation.model) {
        event["model"] = json!(model);
    }
    match moment {
        Moment::ToolStart(tool, _) => {
            named(&mut event, *tool)?;
            for (name, value) in consulted {
                event[name] = value.clone();
            }
        }
        Moment::ToolEnd(tool, ended) => {
            named(&mut event, *tool)?;
            if let Some(failed) = ended.failed {
                event["failed"] = json!(failed);
            }
        }
        Moment::Request(made) => {
            for (name, said) in [
                ("eventId", made.id.map(|id| json!(id))),
                ("tools", made.tools.as_ref().map(|tools| json!(tools))),
                ("group", made.group.map(Group::event)),
                (
                    "hostVersion",
                    made.service.host_version.map(|said| json!(said)),
                ),
                ("provider", made.service.provider.map(|said| json!(said))),
            ] {
                if let Some(said) = said {
                    event[name] = said;
                }
            }
            event["tokens"] = observation.scene.provider.tokens(&made.counters);
        }
        Moment::TurnEnd => {
            if let Some(usage) = &observation.usage {
                event["tokens"] = observation.scene.provider.tokens(usage);
            }
        }
        _ => {}
    }
    Some(event)
}

/// Gives a tool call's `event` its tool and its id.
pub(super) fn named(event: &mut Value, tool: Tool) -> Option<()> {
    event["tool"] = json!(tool.name()?);
    event["call"] = json!(tool.call()?);
    Some(())
}

/// Whether what a tool call's start `consulted` names an edit under `spec/`.
fn edits_spec(consulted: &Map<String, Value>) -> bool {
    consulted.get("edits").is_some_and(names_spec)
}

#[cfg(test)]
mod tests {
    use super::super::observation::Work;
    use super::{Activity, Moment, Tool, WATCHED};
    use crate::yard::session::guard::Before;

    fn starting(activity: &mut Activity, call: &str) {
        let kept = Before {
            dir: "/w".to_owned(),
            born: true,
            mark: None,
            told_first: false,
            concludes: false,
        };
        let tool = Tool::new(Some("shell"), Some(call));
        activity.watch(&Moment::ToolStart(tool, Work::Other), Some(kept));
    }

    #[test]
    fn a_full_watch_list_forgets_its_oldest_call_whatever_the_calls_are_named() {
        let mut activity = Activity::default();
        for at in 0..WATCHED {
            starting(&mut activity, &format!("call-{at:03}"));
        }
        starting(&mut activity, "aaa-newest");
        let calls: Vec<&str> = activity
            .heads
            .iter()
            .map(|(call, _)| call.as_str())
            .collect();
        assert_eq!(calls.len(), WATCHED);
        assert_eq!(calls.first(), Some(&"call-001"), "the oldest call went");
        assert_eq!(calls.last(), Some(&"aaa-newest"), "the newest call stays");
    }
}
