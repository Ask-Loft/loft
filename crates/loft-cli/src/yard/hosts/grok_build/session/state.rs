//! What the provider keeps of a session, and how a hook of its main agent changes it: the turn under
//! way, the calls that are over, where the agent works and the events yet to be posted.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::call::Moved;
use super::super::event::Event;
use super::super::hook::Hook;
use crate::yard::failure::Failure;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::receipt::Untaken;
use crate::yard::hosts::translator::{
    self, Activity, Judged, Moment, Observation, Prepared, Scene, Work, acts_for_another,
};

/// The most calls a session remembers as over.
const OVER: usize = 64;

/// What the provider keeps of a session.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The events yet to be posted, their fields beside the provider's own.
    #[serde(flatten)]
    outbox: Outbox,
    /// What the Yard translator keeps of the session.
    #[serde(flatten)]
    activity: Activity,
    /// The directory the session's main agent works in, by its real path, as its start or its last
    /// prompt gave it. The Agents Window tells its main agent apart only as a conversation
    /// starts: this is what is known of it afterwards.
    dir: Option<String>,
    /// The Agents Window session whose start in the foreground wrote `dir`, by its very id: a file
    /// system may take another spelling of an id for the same file. None in the Terminal UI, and
    /// where an earlier `loft` wrote the state.
    foreground: Option<String>,
    /// Whether Yard Client waited to be asked as the agent said where it works, and has served
    /// nothing of the session since.
    waits: bool,
    turn: Option<Turn>,
    /// The calls that ended, oldest first, so that what a client tells of one again adds nothing.
    over: Vec<Over>,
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

/// An observation of the session's main agent in `scene`, during `turn`. The guards judge its tool
/// calls; neither client's hooks are asked to hold a turn open. A shell call that would act for
/// another agent is refused before they do.
pub fn observed<'a>(
    scene: &'a Scene,
    turn: Option<&'a str>,
    moment: Moment<'a>,
) -> Observation<'a> {
    let guarded = matches!(moment, Moment::ToolStart(..) | Moment::ToolEnd(..));
    let refused = match &moment {
        Moment::ToolStart(_, work) => acts_for_another(work, scene),
        _ => None,
    };
    Observation {
        turn,
        guarded,
        refused: refused.map(|other| {
            format!(
                "`loft yard {}` would act for another agent of this session than the main agent, \
                 which runs it. Leave `--agent` and `--agent-type` out: in Grok Build only the \
                 main agent keeps Yard Log.",
                other.command
            )
        }),
        ..Observation::new(scene, moment)
    }
}

impl State {
    /// Where the session's main agent is known to work.
    pub fn dir(&self) -> Option<&str> {
        let dir = self.dir.as_deref();
        dir.filter(|dir| Path::new(dir).is_absolute())
    }

    /// The session whose start in the foreground is recorded.
    pub fn foreground(&self) -> Option<&str> {
        self.foreground.as_deref()
    }

    /// Takes in a start of the main agent in `dir`, of the session `foreground` in the Agents Window,
    /// in which Yard Client `waits` to be asked or not.
    pub fn starts_in(&mut self, dir: &str, foreground: Option<&str>, waits: bool) {
        self.works_in(Some(dir));
        self.foreground = foreground.map(str::to_owned);
        self.waits = waits;
    }

    /// Whether a prompt of the session's main agent was heard already.
    pub fn prompted(&self) -> bool {
        self.activity.prompted()
    }

    /// Whether Yard Client waited to be asked when it last heard of the session.
    pub const fn waits(&self) -> bool {
        self.waits
    }

    pub fn works_in(&mut self, dir: Option<&str>) {
        self.dir = dir.map(str::to_owned);
    }

    /// The events yet to be posted, those in flight first.
    pub fn held(self) -> (Vec<Value>, Vec<Value>) {
        (self.outbox.in_flight, self.outbox.events)
    }

    /// Puts the next batch to be posted in flight, and gives it; none where nothing waits.
    pub fn detach(&mut self) -> Option<Vec<Value>> {
        self.outbox.detach()
    }

    /// Lets go of the batch in flight but for what is `untaken`, and gives whether more waits.
    pub fn settle(&mut self, untaken: &Untaken) -> bool {
        self.outbox.settle_by(untaken);
        !self.outbox.events.is_empty()
    }

    /// Reads the facts of `observation` against what the session keeps and has yet to post, and
    /// records in Yard Log what it ends there.
    pub fn prepare<'a>(
        &self,
        observation: &'a Observation<'a>,
        held: &dyn Fn() -> (Vec<Value>, Vec<Value>),
    ) -> Prepared<'a> {
        translator::prepare(observation, &self.activity, held).settling(&self.activity)
    }

    /// The turn under way, by its id.
    pub fn under_way(&self) -> Option<&str> {
        let turn = self.turn.as_ref().filter(|turn| turn.open)?;
        turn.id.as_deref()
    }

    /// Queues `events`, each under an id of its own, by which the page server keeps one posted
    /// again only once.
    pub fn keep(&mut self, mut events: Vec<Value>) {
        for event in &mut events {
            event["eventId"] = json!(uuid::Uuid::new_v4().to_string());
        }
        self.outbox.keep(events);
    }

    /// Ends the turn under way, where one is.
    fn end_turn(&mut self, scene: &Scene) -> Result<(), Failure> {
        let Some(turn) = self.turn.as_mut().filter(|turn| turn.open) else {
            return Ok(());
        };
        turn.open = false;
        let id = turn.id.clone();
        let ending = observed(scene, id.as_deref(), Moment::TurnEnd);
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

    /// Takes in `hook` as `prepared`, and gives what it came to. The main agent's work ends as its
    /// session does, or where the person interrupted the very turn under way: a stop that names no
    /// turn, or one that is over, may come late and says nothing of the work under way.
    pub fn take(
        &mut self,
        hook: &Hook,
        scene: &Scene,
        prepared: Prepared,
    ) -> Result<Taken, Failure> {
        self.waits = false;
        let call = hook.call.as_ref().and_then(|call| call.tool.call());
        let over = self.over.iter().find(|over| Some(&*over.call) == call);
        let over = over.map(|over| over.refused);
        match hook.event {
            Event::Stop | Event::Interrupted => {
                // An interruption that names no turn may be one of a turn before: the turn under
                // way, where it has a name, has an end of its own to come. A stop with none ends
                // it, as a client gives one while its session ends.
                let interrupted = hook.event == Event::Interrupted;
                let unsaid = interrupted && hook.turn.is_none();
                let stopped = !(unsaid && self.under_way().is_some()) && self.stops(hook.turn);
                if stopped {
                    self.end_turn(scene)?;
                }
                let ended = stopped && interrupted && !unsaid;
                return Ok(Taken {
                    refused: None,
                    ended,
                });
            }
            Event::Prompt => {
                let again = hook.turn.is_some() && self.under_way() == hook.turn;
                if again {
                    return Ok(Taken::default());
                }
                // A prompt sent while a turn runs replaces the turn, which no hook then ends.
                self.end_turn(scene)?;
                self.begins(hook.turn);
                self.works_in(Some(scene.dir()));
            }
            Event::SessionEnd => self.end_turn(scene)?,
            Event::Tool(Moved::Ran | Moved::Failed) if over.is_some() => {
                return Ok(Taken::default());
            }
            _ => {}
        }
        let translated = prepared.translate(&mut self.activity)?;
        let judged = translated.judged.filter(Judged::refuses);
        let refused = translated
            .refused
            .or_else(|| judged.map(|judged| judged.breach.message()));
        if refused.is_none() || over != Some(true) {
            self.keep(translated.events);
        }
        if let Some(call) = call {
            self.over.retain(|over| over.call != call);
            let refused = refused.is_some();
            if refused || hook.event != Event::Tool(Moved::Begins) {
                let call = call.to_owned();
                self.over.push(Over { call, refused });
                let more = self.over.len().saturating_sub(OVER);
                self.over.drain(..more);
            }
        }
        Ok(Taken {
            refused,
            ended: hook.event == Event::SessionEnd,
        })
    }
}

/// What a hook of the main agent came to.
#[derive(Default)]
pub struct Taken {
    /// Why its call is refused, in words.
    pub refused: Option<String>,
    /// Whether it ended the agent's work: its session, or the turn under way by an interruption.
    pub ended: bool,
}

/// What `hook` of the session's main agent reports, with the work of its call taken out of it.
pub fn moment<'a>(hook: &mut Hook<'a>) -> Moment<'a> {
    match (hook.event, &mut hook.call) {
        (Event::SessionEnd, _) => Moment::SessionEnd,
        (Event::Prompt, _) => Moment::TurnStart,
        (Event::Stop, _) => Moment::TurnEnd,
        (Event::Interrupted, _) => Moment::TurnInterrupted,
        (Event::Tool(Moved::Begins), Some(call)) => {
            let work = std::mem::replace(&mut call.work, Work::Other);
            Moment::ToolStart(call.tool, work)
        }
        (Event::Tool(_), Some(call)) => Moment::ToolEnd(call.tool, call.ended),
        _ => Moment::SessionStart,
    }
}
