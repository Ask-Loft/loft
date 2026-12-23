//! A session's activity in one branch's Yard Log, as its events build it: each of the main
//! agent's turns, each subagent's run, each stretch of each agent's plan mode and spec mode, as
//! the mode machine (`yardlog::modes`) gives them, and each shell command that runs `loft`, with
//! when it started and when it ended. Of a session whose main agent is a T3 delegate it names the
//! launcher, and keeps each turn with the stage it worked for. The page server keeps it in `activity/<session id>.yaml` in
//! Yard Log's folder.

use std::collections::BTreeMap;

use loftspec::base::yaml::{Out, write};
use yardlog::modes::{Mode, Modes, Stretch};
use yardlog::{Delegate, Time};

use crate::yard::session::event::{Event, Who};

/// A stretch of time, still going on where it has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Span {
    started: Time,
    ended: Option<Time>,
}

impl Span {
    const fn from(at: Time) -> Self {
        Self {
            started: at,
            ended: None,
        }
    }

    fn fields(&self) -> Vec<(&'static str, Out)> {
        let mut fields = vec![("started", time(self.started))];
        if let Some(ended) = self.ended {
            fields.push(("ended", time(ended)));
        }
        fields
    }
}

/// A turn of the main agent, with the stage the agent worked for as it started.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Turn {
    span: Span,
    stage: Option<String>,
    /// Whether it started before the agent was known for a T3 delegate, so that its stage may be
    /// its launcher's all the same.
    unlinked: bool,
}

/// A subagent's run, with the stage it worked for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    id: String,
    kind: String,
    span: Span,
    stage: Option<String>,
}

/// A breach a guard kept (the Feature "Guard each mode"): when, its rule, what the guard did,
/// for a subagent's, its id and type, and for one kept once its commit was made, the commit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Guarded {
    at: Time,
    rule: String,
    response: String,
    who: Who,
    stage: Option<String>,
    commit: Option<String>,
}

/// A shell command that ran `loft`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LoftRun {
    commands: Vec<String>,
    who: Who,
    span: Span,
    failed: Option<bool>,
    stage: Option<String>,
}

/// What is known of a session as an event of it is kept: the last descriptor it posted, and the
/// launch of its main agent, where that is a T3 delegate.
#[derive(Clone, Copy, Default)]
pub(super) struct Known<'a> {
    pub(super) adapter: Option<&'a yardlog::session::adapter::Descriptor>,
    pub(super) delegate: Option<&'a Delegate>,
}

/// A session's activity in one branch's Yard Log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    session: String,
    host: String,
    adapter: Option<yardlog::session::adapter::Descriptor>,
    delegate: Option<Delegate>,
    last_ended: Option<Time>,
    turns: Vec<Turn>,
    runs: Vec<Run>,
    /// Each agent's mode, and its stretches of plan and spec mode.
    modes: Modes,
    loft: Vec<LoftRun>,
    /// The breaches the guards kept, in the order they came.
    guards: Vec<Guarded>,
    /// The `loft` runs still going on, by their tool call's id.
    open_loft: BTreeMap<String, usize>,
    /// Whether an event of the session was kept yet.
    heard: bool,
}

fn time(at: Time) -> Out {
    Out::Token(at.to_string())
}

impl Activity {
    pub fn new(session: &str) -> Self {
        Self {
            session: session.to_owned(),
            ..Self::default()
        }
    }

    /// Keeps what `event` starts or ends, `stage` the stage it counts toward, with what is `known` of
    /// its session; says whether it changed anything.
    pub(super) fn apply(&mut self, event: &Event, stage: Option<&str>, known: Known<'_>) -> bool {
        let mut metadata_changed = false;
        if let Some(adapter) = known.adapter {
            metadata_changed = self.adapter.replace(adapter.clone()).as_ref() != Some(adapter);
        }
        if let Some(delegate) = known.delegate {
            metadata_changed |= self.delegate.replace(delegate.clone()).as_ref() != Some(delegate);
        }
        self.host.clone_from(&event.host);
        let at = event.at;
        let main = event.who.is_main();
        let mut changed = metadata_changed;
        if !self.heard && event.made_where_it_works() {
            self.heard = true;
            // A turn under way when Yard Log opened is kept from the first event heard of it;
            // an event the person made, such as an approval's, is not one of the session's own,
            // and one a write of Yard Log made is no sign of a turn.
            if main && event.kind != "turn.start" {
                changed |= self.turn_started(at, stage);
            }
        }
        if let Some(input) = crate::yard::session::modes::input(event) {
            changed |= self.modes.apply(&event.agent(), input, at);
        }
        changed |= match event.kind.as_str() {
            "turn.start" if main => self.turn_started(at, stage),
            "turn.end" if main => self.turn_ended(at),
            "subagent.start" => self.run_started(event, stage),
            "subagent.end" => self.run_ended(event),
            "tool.start" => self.tool_started(event, stage),
            "tool.end" => self.tool_ended(event),
            "guard" => self.guarded(event, stage),
            _ => false,
        };
        if main && self.delegate.is_some() {
            changed |= self.place_turn(stage);
        }
        if changed {
            self.last_ended = Some(at);
        }
        changed
    }

    /// Starts a turn at `at`, which works for `stage`, unless one is still going on.
    fn turn_started(&mut self, at: Time, stage: Option<&str>) -> bool {
        let last = self.turns.last();
        if last.is_some_and(|turn| turn.span.ended.is_none()) {
            return false;
        }
        self.turns.push(Turn {
            span: Span::from(at),
            stage: stage.map(ToOwned::to_owned),
            unlinked: self.delegate.is_none(),
        });
        true
    }

    /// Ends the last turn at `at`, where it is still going on.
    fn turn_ended(&mut self, at: Time) -> bool {
        let last = self.turns.last_mut();
        last.filter(|turn| turn.span.ended.is_none())
            .is_some_and(|turn| {
                turn.span.ended = Some(at);
                true
            })
    }

    /// Gives the last turn, where it started before the link of the T3 delegate to its launcher was
    /// known, the stage an event of the delegate made after it counts toward: that of its launcher.
    fn place_turn(&mut self, stage: Option<&str>) -> bool {
        let last = self.turns.last_mut();
        let Some(turn) = last.filter(|turn| turn.unlinked) else {
            return false;
        };
        turn.unlinked = false;
        if turn.stage.is_none() {
            turn.stage = stage.map(ToOwned::to_owned);
        }
        turn.stage.is_some()
    }

    fn guarded(&mut self, event: &Event, stage: Option<&str>) -> bool {
        let (Some(rule), Some(response)) = (
            event.posted["rule"].as_str(),
            event.posted["response"].as_str(),
        ) else {
            return false;
        };
        self.guards.push(Guarded {
            at: event.at,
            rule: rule.to_owned(),
            response: response.to_owned(),
            who: event.who.clone(),
            stage: stage.map(ToOwned::to_owned),
            commit: event.posted["commit"].as_str().map(ToOwned::to_owned),
        });
        true
    }

    fn run_started(&mut self, event: &Event, stage: Option<&str>) -> bool {
        let Who::Sub { id, kind } = &event.who else {
            return false;
        };
        self.runs.push(Run {
            id: id.clone(),
            kind: kind.clone(),
            span: Span::from(event.at),
            stage: stage.map(ToOwned::to_owned),
        });
        true
    }

    fn run_ended(&mut self, event: &Event) -> bool {
        let Who::Sub { id, .. } = &event.who else {
            return false;
        };
        let open = self
            .runs
            .iter_mut()
            .rev()
            .find(|run| &run.id == id && run.span.ended.is_none());
        open.is_some_and(|run| {
            run.span.ended = Some(event.at);
            true
        })
    }

    fn tool_started(&mut self, event: &Event, stage: Option<&str>) -> bool {
        let commands = event.loft();
        let (false, Some(call)) = (commands.is_empty(), event.call()) else {
            return false;
        };
        self.open_loft.insert(call.to_owned(), self.loft.len());
        self.loft.push(LoftRun {
            commands,
            who: event.who.clone(),
            span: Span::from(event.at),
            failed: None,
            stage: stage.map(ToOwned::to_owned),
        });
        true
    }

    fn tool_ended(&mut self, event: &Event) -> bool {
        let Some(at) = event.call().and_then(|call| self.open_loft.remove(call)) else {
            return false;
        };
        let run = &mut self.loft[at];
        run.span.ended = Some(event.at);
        run.failed = event.failed();
        true
    }

    /// The activity file's text.
    pub fn text(&self) -> String {
        let mut fields = vec![("session", Out::Token(self.session.clone()))];
        if !self.host.is_empty() {
            fields.push(("host", Out::Token(self.host.clone())));
        }
        if let Some(adapter) = &self.adapter {
            fields.push(("adapter", adapter.yaml()));
        }
        if let Some(delegate) = &self.delegate {
            fields.push(("delegate", delegate.yaml()));
        }
        if let Some(at) = self.last_ended {
            fields.push(("lastEnded", time(at)));
        }
        if !self.turns.is_empty() {
            let delegated = self.delegate.is_some();
            let turns = self.turns.iter().map(|turn| turn_fields(turn, delegated));
            fields.push(("turns", Out::Sequence(turns.collect())));
        }
        if !self.runs.is_empty() {
            let runs = self.runs.iter().map(subagent_run);
            fields.push(("subagents", Out::Sequence(runs.collect())));
        }
        for mode in [Mode::Plan, Mode::Spec] {
            let stretches: Vec<Out> = self.modes.stretches_of(mode).map(stretch_fields).collect();
            if !stretches.is_empty() {
                fields.push((mode.name(), Out::Sequence(stretches)));
            }
        }
        if !self.loft.is_empty() {
            let runs = self.loft.iter().map(loft_run);
            fields.push(("loft", Out::Sequence(runs.collect())));
        }
        if !self.guards.is_empty() {
            let guards = self.guards.iter().map(guard_fields);
            fields.push(("guards", Out::Sequence(guards.collect())));
        }
        write(&Out::Mapping(fields))
    }
}

/// A turn as the activity file writes it: when it started and ended, and for a T3 delegate's, where
/// `delegated`, the stage it worked for.
fn turn_fields(turn: &Turn, delegated: bool) -> Out {
    let mut fields = turn.span.fields();
    if let Some(stage) = turn.stage.as_ref().filter(|_| delegated) {
        fields.push(("stage", Out::Token(stage.clone())));
    }
    Out::Mapping(fields)
}

/// A stretch of plan or spec mode as the activity file writes it: when it started and ended,
/// and for a subagent's, its id and type.
fn stretch_fields(stretch: &Stretch) -> Out {
    let mut fields = Span {
        started: stretch.started,
        ended: stretch.ended,
    }
    .fields();
    if let Some(sub) = &stretch.agent.subagent {
        fields.push(("agent", Out::Token(sub.id.clone())));
        fields.push(("type", Out::Token(sub.kind.clone())));
    }
    Out::Mapping(fields)
}

fn subagent_run(run: &Run) -> Out {
    let mut fields = vec![
        ("agent", Out::Token(run.id.clone())),
        ("type", Out::Token(run.kind.clone())),
    ];
    fields.extend(run.span.fields());
    if let Some(stage) = &run.stage {
        fields.push(("stage", Out::Token(stage.clone())));
    }
    Out::Mapping(fields)
}

fn loft_run(run: &LoftRun) -> Out {
    let commands = run.commands.iter().cloned().map(Out::Token).collect();
    let mut fields = vec![("commands", Out::Sequence(commands))];
    fields.extend(run.who.fields());
    fields.extend(run.span.fields());
    if let Some(failed) = run.failed {
        fields.push(("failed", Out::Plain(failed.to_string())));
    }
    if let Some(stage) = &run.stage {
        fields.push(("stage", Out::Token(stage.clone())));
    }
    Out::Mapping(fields)
}

/// A breach as the activity file writes it: when, its rule, what the guard did, for a
/// subagent's, its id and type, and the commit it names.
fn guard_fields(guard: &Guarded) -> Out {
    let mut fields = vec![
        ("at", time(guard.at)),
        ("rule", Out::Token(guard.rule.clone())),
        ("response", Out::Token(guard.response.clone())),
    ];
    if let Who::Sub { id, kind } = &guard.who {
        fields.push(("agent", Out::Token(id.clone())));
        fields.push(("type", Out::Token(kind.clone())));
    }
    if let Some(stage) = &guard.stage {
        fields.push(("stage", Out::Token(stage.clone())));
    }
    if let Some(commit) = &guard.commit {
        fields.push(("commit", Out::Token(commit.clone())));
    }
    Out::Mapping(fields)
}
