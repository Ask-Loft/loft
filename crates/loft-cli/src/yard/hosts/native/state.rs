//! What a provider keeps of a session, and how a hook of its main agent changes it: the turn under
//! way, the calls that began and those that are over, and the events yet to be posted.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog::Time;

use super::report::{Event, Report};
use crate::yard::failure::Failure;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::receipt::Untaken;
use crate::yard::hosts::translator::{
    self, Activity, CallIds, Counters, Judged, Keep, Moment, Observation, Prepared, Scene, Service,
    Started, Translated,
};
use crate::yard::session::digest::json_hex;

/// The most calls a session remembers as over, of a host that may give an id again: one that names one
/// call by an id has every call of the turn remembered, and none after it.
const CALLS: usize = 64;

/// Why a call that a guard refused stays refused where a hook tells of it again, though nothing
/// would refuse it by then.
const REFUSED: &str = "Loft refused this very tool call when it was first told of. Make the call \
    again to have it judged as things now stand.";

/// The whole state a provider keeps of a session: what every provider keeps of one, beside what is
/// its own.
pub trait Keeps: Clone + Default + PartialEq + Serialize + DeserializeOwned {
    fn kept(&self) -> &Kept;

    fn kept_mut(&mut self) -> &mut Kept;

    /// Whether the state, found where that of `session` lies, is that session's: a file system may
    /// take another spelling of an id for the same file.
    fn is_of(&self, _session: &str) -> bool {
        true
    }

    /// Keeps what is the provider's own of a hook in `scene`, by which a turn `begins` or not.
    fn heard(&mut self, _scene: &Scene, _begins: bool) {}
}

/// What every provider keeps of a session.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The events yet to be posted, their fields beside the provider's own.
    #[serde(flatten)]
    outbox: Outbox,
    /// What the Yard translator keeps of the session.
    #[serde(flatten)]
    activity: Activity,
    turn: Option<Turn>,
    /// The calls that ended, oldest first, so that what a client tells of one again adds nothing.
    over: Vec<Over>,
    /// The calls of the latest turn that began and are not over, where the host names one call by an
    /// id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    begun: Vec<String>,
}

/// A provider with nothing of its own to keep keeps this alone.
impl Keeps for Kept {
    fn kept(&self) -> &Kept {
        self
    }

    fn kept_mut(&mut self) -> &mut Kept {
        self
    }
}

/// The session's latest turn.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Turn {
    id: Option<String>,
    open: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Over {
    call: String,
    /// Whether a guard refused it, so that it never ran.
    refused: bool,
}

/// What a session remembers of a call by its id.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Known {
    Begun,
    Ended,
    Refused,
}

impl Known {
    /// Why the call, which a hook tells of again, stays refused, where it was.
    pub(super) fn refusal(self) -> Option<String> {
        (self == Self::Refused).then(|| REFUSED.to_owned())
    }
}

/// A model request of the main agent, as its host counts it.
pub struct Request {
    /// The id of its event ([`request_id`]), by which the page server keeps it once however often it is told of.
    pub id: String,
    pub at: Time,
    pub model: String,
    pub counters: Counters,
}

/// The id of the event that tells of the request a host's runtime calls `id` in `session`: the same however
/// often the request is told of, and one from which `id` cannot be read.
pub fn request_id(host: &str, session: &str, id: &str) -> String {
    format!("{host}-request-{}", json_hex(&json!([session, id])))
}

/// What a hook of the main agent came to.
#[derive(Default)]
pub struct Taken {
    /// Why its call is refused, in words.
    pub refused: Option<String>,
    /// Whether it ended the agent's work: its session, or the turn under way by an interruption.
    pub ended: bool,
}

impl Kept {
    /// The events yet to be posted, those in flight first.
    pub(super) fn held(self) -> (Vec<Value>, Vec<Value>) {
        (self.outbox.in_flight, self.outbox.events)
    }

    /// Puts the next batch to be posted in flight, and gives it; none where nothing waits.
    pub(super) fn detach(&mut self) -> Option<Vec<Value>> {
        self.outbox.detach()
    }

    /// Lets go of the batch in flight but for what is `untaken`, and gives whether more waits.
    pub(super) fn settle(&mut self, untaken: &Untaken) -> bool {
        self.outbox.settle_by(untaken);
        !self.outbox.events.is_empty()
    }

    /// Reads the facts of `observation` against what the session keeps and has yet to post, and
    /// records in Yard Log the runs of checks it starts, once `keep` has kept them, and those it ends.
    /// With no `keep` it starts none. A refusal records nothing, since Yard Log may be waited for: an
    /// end that waits there is left to the next hook.
    pub(super) fn prepare<'a>(
        &self,
        observation: &'a Observation<'a>,
        held: &dyn Fn() -> (Vec<Value>, Vec<Value>),
        keep: Option<Keep>,
    ) -> Prepared<'a> {
        let judged = translator::judge(observation, &self.activity, held);
        if judged.refuses() {
            return judged;
        }
        let started = match keep {
            Some(_) => judged.starting(&self.activity, keep),
            None => judged,
        };
        started.settling(&self.activity)
    }

    /// Keeps the `runs` of checks that `call` is about to start, of a host whose ids say `ids`, and
    /// gives whether they are to start: not where another hook of the call was here first.
    pub(super) fn starts(&mut self, call: &str, runs: &Started, ids: CallIds) -> bool {
        let told = ids == CallIds::OneCall && self.known(call).is_some();
        !told && self.activity.keep_runs(call, runs)
    }

    /// The turn under way, by its id.
    pub fn under_way(&self) -> Option<&str> {
        let turn = self.turn.as_ref().filter(|turn| turn.open)?;
        turn.id.as_deref()
    }

    /// Whether `report` is the prompt of a turn that is not under way yet.
    pub(super) fn is_begun_by(&self, report: &Report) -> bool {
        let again = report.turn.is_some() && self.under_way() == report.turn;
        report.event == Event::Prompt && !again
    }

    /// Queues `events`, each under the id it has or one of its own, by which the page server keeps one
    /// posted again only once.
    pub(super) fn keep(&mut self, mut events: Vec<Value>) {
        for event in (events.iter_mut()).filter(|event| event.get("eventId").is_none()) {
            event["eventId"] = json!(uuid::Uuid::new_v4().to_string());
        }
        self.outbox.keep(events);
    }

    /// What the session remembers of the call `call`.
    fn known(&self, call: &str) -> Option<Known> {
        if let Some(over) = self.over.iter().find(|over| over.call == call) {
            let known = if over.refused {
                Known::Refused
            } else {
                Known::Ended
            };
            return Some(known);
        }
        let begun = self.begun.iter().any(|begun| begun == call);
        begun.then_some(Known::Begun)
    }

    /// Whether `report` ends a call of which nothing more is taken in: one that is over, or, where the
    /// host's `ids` name one call each, one the turn never saw begin, whose end comes late from another.
    pub(super) fn is_told(&self, report: &Report, ids: CallIds) -> bool {
        let named = report.call_id().filter(|_| report.ends_call());
        named.is_some_and(|call| match self.known(call) {
            Some(Known::Begun) => false,
            Some(_) => true,
            None => ids == CallIds::OneCall,
        })
    }

    /// What the turn knows of the call that `report` begins again, where the host's `ids` name one call
    /// each.
    pub(super) fn begun_before(&self, report: &Report, ids: CallIds) -> Option<Known> {
        let begins = ids == CallIds::OneCall && report.begins();
        let call = report.call_id().filter(|_| begins)?;
        self.known(call)
    }

    /// Ends the turn under way, where one is.
    fn end_turn(&mut self, scene: &Scene) -> Result<(), Failure> {
        let Some(turn) = self.turn.as_mut().filter(|turn| turn.open) else {
            return Ok(());
        };
        turn.open = false;
        let id = turn.id.clone();
        self.happened(&Observation {
            turn: id.as_deref(),
            guarded: false,
            ..Observation::new(scene, Moment::TurnEnd)
        })
    }

    /// Takes in that the main agent in `scene` made `request` in the turn under way.
    ///
    /// # Errors
    ///
    /// The clock cannot be read.
    pub fn requested(&mut self, scene: &Scene, request: Request) -> Result<(), Failure> {
        let turn = self.under_way().map(str::to_owned);
        let made = Moment::Request {
            id: Some(&request.id),
            tools: None,
            counters: request.counters,
            service: Service::default(),
        };
        self.happened(&Observation {
            turn: turn.as_deref(),
            guarded: false,
            at: Some(request.at),
            model: Some(&request.model),
            ..Observation::new(scene, made)
        })
    }

    /// Keeps the events of `observation`, which is not `guarded`: its session's lock is held, under which
    /// Yard Log is not waited for.
    fn happened(&mut self, observation: &Observation) -> Result<(), Failure> {
        let nothing = || (Vec::new(), Vec::new());
        let prepared = translator::prepare(observation, &self.activity, &nothing);
        let translated = prepared.translate(&mut self.activity)?;
        self.keep(translated.events);
        Ok(())
    }

    /// Whether a stop of the turn `id` ends a turn of the session. A client may tell of a turn's
    /// end late, twice, or once more with no turn named as its session ends.
    fn stops(&mut self, id: Option<&str>) -> bool {
        match (&self.turn, id) {
            (Some(turn), Some(id)) => turn.open && turn.id.as_deref().is_none_or(|own| own == id),
            (Some(turn), None) => turn.open,
            // The hook was installed in the middle of a turn.
            (None, Some(id)) => {
                self.begins(Some(id));
                true
            }
            (None, None) => false,
        }
    }

    fn begins(&mut self, id: Option<&str>) {
        self.turn = Some(Turn {
            id: id.map(str::to_owned),
            open: true,
        });
    }

    /// Takes in a turn's end by itself, or by the person's interruption of the very turn under way,
    /// which ends the agent's work: a stop that names no turn, or one that is over, may come late and
    /// says nothing of the work under way.
    fn take_stop(&mut self, report: &Report, scene: &Scene) -> Result<Taken, Failure> {
        // An interruption that names no turn may be one of a turn before: the turn under way, where
        // it has a name, has an end of its own to come. A stop with none ends it, as a client gives
        // one while its session ends.
        let interrupted = report.event == Event::Interrupted;
        let unsaid = interrupted && report.turn.is_none();
        let stopped = !(unsaid && self.under_way().is_some()) && self.stops(report.turn);
        if stopped {
            self.end_turn(scene)?;
        }
        Ok(Taken {
            refused: None,
            ended: stopped && interrupted && !unsaid,
        })
    }

    /// Takes in `report` as `prepared`, and gives what it came to. The main agent's work ends as its
    /// session does, or where the person interrupted it.
    pub(super) fn take(
        &mut self,
        report: &Report,
        scene: &Scene,
        prepared: Prepared,
    ) -> Result<Taken, Failure> {
        let ids = scene.provider.call_ids;
        match report.event {
            Event::Stop | Event::Interrupted => return self.take_stop(report, scene),
            Event::Prompt => {
                if !self.is_begun_by(report) {
                    return Ok(Taken::default());
                }
                // A prompt sent while a turn runs replaces the turn, which no hook then ends.
                self.end_turn(scene)?;
                self.begins(report.turn);
                if ids == CallIds::OneCall {
                    // The next turn's ids are its own.
                    self.over.clear();
                    self.begun.clear();
                    self.activity.forget_calls();
                }
            }
            Event::SessionEnd => self.end_turn(scene)?,
            Event::Tool(_) if self.is_told(report, ids) => return Ok(Taken::default()),
            _ => {}
        }
        let known = self.begun_before(report, ids);
        let prepared = match known {
            Some(known) => prepared.again(known == Known::Ended),
            None => prepared,
        };
        let translated = prepared.translate(&mut self.activity)?;
        Ok(Taken {
            refused: self.take_events(report, known, translated, ids),
            ended: report.event == Event::SessionEnd,
        })
    }

    /// Keeps the events of `report` as `translated`, and what became of its call, of which the turn
    /// `known` something where it begins again, by a host whose ids say `ids`. Gives why the call is
    /// refused, where it is.
    fn take_events(
        &mut self,
        report: &Report,
        known: Option<Known>,
        translated: Translated,
        ids: CallIds,
    ) -> Option<String> {
        let call = report.call_id();
        let judged = translated.judged.filter(Judged::refuses);
        let refused = translated
            .refused
            .or_else(|| judged.map(|judged| judged.breach.message()));
        match known {
            Some(Known::Refused) => return refused.or_else(|| Known::Refused.refusal()),
            Some(_) if refused.is_none() => return None,
            _ => {}
        }
        let was = call.and_then(|call| self.known(call));
        if refused.is_none() || was != Some(Known::Refused) {
            self.keep(translated.events);
        }
        if let Some(call) = call {
            self.over.retain(|over| over.call != call);
            self.begun.retain(|begun| begun != call);
            if refused.is_some() || !report.begins() {
                self.over.push(Over {
                    call: call.to_owned(),
                    refused: refused.is_some(),
                });
            } else if ids == CallIds::OneCall {
                self.begun.push(call.to_owned());
            }
            if ids == CallIds::MayRecur {
                let more = self.over.len().saturating_sub(CALLS);
                self.over.drain(..more);
            }
        }
        refused
    }
}
