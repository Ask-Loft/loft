//! What the command hooks keep of a session between them, in
//! `~/.yard/claude/activity/<session>.json`: the translator's activity, and what is Claude Code's
//! alone. The Loft mod posts the tool calls, in the background, so the hooks keep the edits under
//! `spec/` they hear for the guards, each with its place among the events logged, until the
//! session ends: a guard hears an edit though the mod's event of it is still to come, and hears it
//! where it was made though that event comes after what ended its stretch of `spec`. The file also
//! keeps what the session saw of Yard's tools ([`super::tools`]).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog::{Agent, Time};

use super::legacy;
use super::tools::{Registered, Sight};
use crate::yard::failure::Failure;
use crate::yard::hosts::translator::{self, Activity, Moment, Observation, Prepared, Translated};
use crate::yard::session::event::names_spec;
use crate::yard::session::guard::{Before, HEARD_AFTER, logged_so_far};

/// The most edits under `spec/` kept at once.
const EDITS: usize = 64;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    #[serde(flatten)]
    activity: Activity,
    /// The `tool.start` of each edit under `spec/` that no guard refused and that is not known to
    /// have failed, oldest first, placed where it started or, once it ended, where it ended.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spec_edits: Vec<Value>,
    /// The commits an earlier `loft` kept before the shell calls it watched, each by its call's
    /// id as that `loft` named a file by it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    migrated: Vec<(String, Before)>,
    /// The runs an earlier `loft` kept of the shell calls that started them, by their keys, each by its
    /// call's id as that `loft` named a file by it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    migrated_runs: Vec<(String, Vec<String>)>,
    /// What the session saw of Yard's tools: the mod's registration of them and its first call
    /// of one.
    #[serde(flatten)]
    sight: Sight,
}

impl Session {
    /// Keeps the mod's registration of Yard's tools in the session, unless one is kept already.
    pub fn register(&mut self, registered: Registered) {
        self.sight.register(registered);
    }

    /// Keeps the session's first call of one of Yard's tools, where `moment` starts it, at `at`.
    pub fn heard(&mut self, moment: &Moment, at: Time) {
        if let Moment::ToolStart(tool, _) = moment {
            self.sight.heard(tool.name(), at);
        }
    }

    /// The events the guards hear of the session beside its event log.
    pub fn held(&self) -> Vec<Value> {
        self.spec_edits.clone()
    }

    /// Whether a prompt of the session was heard already.
    pub fn prompted(&self) -> bool {
        self.activity.prompted()
    }

    /// What the translator reads of `observation` as the session stands.
    pub fn prepare<'a>(&mut self, observation: &'a Observation<'a>) -> Prepared<'a> {
        self.meet(&observation.moment);
        let held = || (Vec::new(), self.held());
        translator::prepare(observation, &self.activity, &held).settling(&self.activity)
    }

    /// Tells Yard Log a last time of the end of each run that it could not take before, as
    /// `observation` ends the session.
    pub fn settle(&self, observation: &Observation) {
        self.activity.settle_runs(observation);
    }

    /// Gives a shell call that ends as `moment` the commit an earlier `loft` kept before it and the
    /// runs it kept of it. A call that starts now is none that `loft` heard, whatever file name its
    /// id would have.
    fn meet(&mut self, moment: &Moment) {
        let (call, ends) = match moment {
            Moment::ToolStart(tool, _) => (tool.call(), false),
            Moment::ToolEnd(tool, _) => (tool.call(), true),
            _ => return,
        };
        let carried = !(self.migrated.is_empty() && self.migrated_runs.is_empty());
        let Some(call) = call.filter(|_| carried) else {
            return;
        };
        let name = legacy::file_name(call);
        let before = taken(&mut self.migrated, &name);
        let runs = taken(&mut self.migrated_runs, &name);
        if !ends {
            return;
        }
        if let Some(before) = before {
            self.activity.adopt(call, before);
        }
        if let Some(runs) = runs {
            self.activity.adopt_runs(call, runs);
        }
    }

    /// Translates what `prepared` read of `agent`'s hook, which reports `moment`, and keeps the
    /// edits under `spec/` it tells.
    pub fn translate(
        &mut self,
        prepared: Prepared,
        (agent, moment): (&Agent, &Moment),
    ) -> Result<Translated, Failure> {
        self.meet(moment);
        let translated = prepared.translate(&mut self.activity)?;
        let tells = |event: &Value| event["kind"] == "tool.start" || event["kind"] == "tool.end";
        if translated.events.iter().any(tells) {
            self.keep_edits(&translated.events, logged_so_far(agent));
        }
        Ok(translated)
    }

    /// Keeps the edits under `spec/` that `events` start, heard after `place` in the event log;
    /// moves one that ends there, since it is made by then, and forgets one that fails.
    fn keep_edits(&mut self, events: &[Value], place: u64) {
        for event in events {
            let edit = if event["kind"] == "tool.start" && names_spec(&event["edits"]) {
                Some(event.clone())
            } else if event["kind"] == "tool.end" {
                self.take_edit(event).filter(|_| event["failed"] != true)
            } else {
                None
            };
            if let Some(mut edit) = edit {
                edit[HEARD_AFTER] = json!(place);
                self.spec_edits.push(edit);
            }
        }
        let over = self.spec_edits.len().saturating_sub(EDITS);
        self.spec_edits.drain(..over);
    }

    /// Takes out the edit of the call that `end` ends, where it is one kept.
    fn take_edit(&mut self, end: &Value) -> Option<Value> {
        let call = end["call"].as_str()?;
        let at = self
            .spec_edits
            .iter()
            .position(|kept| kept["call"] == call)?;
        Some(self.spec_edits.remove(at))
    }
}

/// Takes out what `kept` holds by `name`.
fn taken<T>(kept: &mut Vec<(String, T)>, name: &str) -> Option<T> {
    let at = kept.iter().position(|(kept, _)| kept == name)?;
    Some(kept.remove(at).1)
}
