//! What a provider keeps of a session, and how a hook of its main agent changes it: the turn under
//! way, the calls that began and those that are over, and the events yet to be posted.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::report::{Event, Report};
use crate::yard::failure::Failure;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::receipt::Untaken;
use crate::yard::hosts::translator::{
    self, Activity, CallIds, Judged, Moment, Observation, Prepared, Scene, Tool, Translated,
};

/// The most calls a session remembers as begun, and as over.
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
    /// The calls that began in the latest turn, oldest first, where the host names one call by an id.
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
    /// records in Yard Log what it ends there.
    pub(super) fn prepare<'a>(
        &self,
        observation: &'a Observation<'a>,
        held: &dyn Fn() -> (Vec<Value>, Vec<Value>),
    ) -> Prepared<'a> {
        translator::prepare(observation, &self.activity, held).settling(&self.activity)
    }

    /// The turn under way, by its id.
    pub(super) fn under_way(&self) -> Option<&str> {
        let turn = self.turn.as_ref().filter(|turn| turn.open)?;
        turn.id.as_deref()
    }

    /// Whether `report` is the prompt of a turn that is not under way yet.
    pub(super) fn is_begun_by(&self, report: &Report) -> bool {
        let again = report.turn.is_some() && self.under_way() == report.turn;
        report.event == Event::Prompt && !again
    }

    /// Queues `events`, each under an id of its own, by which the page server keeps one posted
    /// again only once.
    pub(super) fn keep(&mut self, mut events: Vec<Value>) {
        for event in &mut events {
            event["eventId"] = json!(uuid::Uuid::new_v4().to_string());
        }
        self.outbox.keep(events);
    }

    /// Whether the call `call` is over, and then whether it was refused.
    fn over(&self, call: Option<&str>) -> Option<bool> {
        let over = self.over.iter().find(|over| Some(&*over.call) == call);
        over.map(|over| over.refused)
    }

    /// Whether `report` ends a call that is over, of which nothing more is taken in.
    pub(super) fn is_told(&self, report: &Report) -> bool {
        report.ends_call() && self.over(report.call_id()).is_some()
    }

    /// Gives `report` of a call that begins, of a host that names one call by its id, what its turn
    /// knows of the call. One that was refused stays refused, for the reason this gives, and starts no
    /// run of a check. One that ended is judged with no name, so that it is no activity a second time.
    pub(super) fn recall(&self, report: &mut Report) -> Option<String> {
        let refused = self.over(report.call_id())?;
        if !refused && let Some(call) = &mut report.call {
            call.tool = Tool::new(call.tool.name(), None);
        }
        refused.then(|| REFUSED.to_owned())
    }

    /// Ends the turn under way, where one is.
    fn end_turn(&mut self, scene: &Scene) -> Result<(), Failure> {
        let Some(turn) = self.turn.as_mut().filter(|turn| turn.open) else {
            return Ok(());
        };
        turn.open = false;
        let id = turn.id.clone();
        let ending = Observation {
            turn: id.as_deref(),
            guarded: false,
            ..Observation::new(scene, Moment::TurnEnd)
        };
        let nothing = || (Vec::new(), Vec::new());
        // Its session's lock is held, under which Yard Log is not waited for.
        let ended = translator::prepare(&ending, &self.activity, &nothing);
        let ended = ended.translate(&mut self.activity)?;
        self.keep(ended.events);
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
        let one_by_id = scene.provider.call_ids == CallIds::OneCall;
        match report.event {
            Event::Stop | Event::Interrupted => return self.take_stop(report, scene),
            Event::Prompt => {
                if !self.is_begun_by(report) {
                    return Ok(Taken::default());
                }
                // A prompt sent while a turn runs replaces the turn, which no hook then ends.
                self.end_turn(scene)?;
                self.begins(report.turn);
                if one_by_id {
                    // The next turn's ids are its own.
                    self.over.clear();
                    self.begun.clear();
                }
            }
            Event::SessionEnd => self.end_turn(scene)?,
            Event::Tool(_) if self.is_told(report) => return Ok(Taken::default()),
            _ => {}
        }
        let translated = prepared.translate(&mut self.activity)?;
        Ok(Taken {
            refused: self.take_events(report, one_by_id, translated),
            ended: report.event == Event::SessionEnd,
        })
    }

    /// Keeps the events of `report` as `translated`, each call's start and end once, also where a call
    /// may begin again as it is named `one_by_id`, and gives why the call is refused, where it is.
    fn take_events(
        &mut self,
        report: &Report,
        one_by_id: bool,
        translated: Translated,
    ) -> Option<String> {
        let call = report.call_id();
        let over = self.over(call);
        let judged = translated.judged.filter(Judged::refuses);
        let refused = translated
            .refused
            .or_else(|| judged.map(|judged| judged.breach.message()));
        let mut events = translated.events;
        if one_by_id && report.begins() {
            if let Some(was_refused) = over {
                return refused.or_else(|| was_refused.then(|| REFUSED.to_owned()));
            }
            let begun = call.is_some_and(|call| self.begun.iter().any(|begun| begun == call));
            if !begun {
                self.begun.extend(call.map(str::to_owned));
                let more = self.begun.len().saturating_sub(CALLS);
                self.begun.drain(..more);
            } else if refused.is_some() {
                events.retain(|event| event["kind"] != "tool.start");
            } else {
                events.clear();
            }
        }
        if refused.is_none() || over != Some(true) {
            self.keep(events);
        }
        if let Some(call) = call {
            self.over.retain(|over| over.call != call);
            if refused.is_some() || !report.begins() {
                self.over.push(Over {
                    call: call.to_owned(),
                    refused: refused.is_some(),
                });
                let more = self.over.len().saturating_sub(CALLS);
                self.over.drain(..more);
            }
        }
        refused
    }
}
