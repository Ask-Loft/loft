//! What the provider keeps of a session: beside what every provider keeps, the runtime's turns and which
//! of the latest one's requests it has taken in, so that each is told of once however many hooks find it.

use serde::{Deserialize, Serialize};

use super::turns::Turns;
use super::usage::{Cursor, Found, Wanted};
use crate::yard::hosts::native::report::Event;
use crate::yard::hosts::native::{Keeps, Kept};
use crate::yard::hosts::translator::Scene;

/// What the provider keeps of a session.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    #[serde(flatten)]
    kept: Kept,
    usage: Usage,
}

/// How far the session's requests are taken in.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Usage {
    /// None before the first prompt.
    turns: Option<Turns>,
    /// The last request taken in, in whatever turn: a turn told of again, once it ended, brings none back.
    after: Cursor,
}

impl Keeps for State {
    fn kept(&self) -> &Kept {
        &self.kept
    }

    fn kept_mut(&mut self) -> &mut Kept {
        &mut self.kept
    }

    /// The time of its prompt names a turn, by which every turn before the latest is known for one.
    fn has_begun(&self, turn: &str) -> bool {
        self.turns().is_some_and(|turns| turns.has_begun(turn))
    }
}

impl State {
    /// The session's turns as far as prompts told of them: by the latest turn alone where an earlier
    /// `loft` kept no more, and none before the first prompt that Yard Client served.
    fn turns(&self) -> Option<Turns> {
        let latest = || {
            let mut turns = Turns::first(self.kept.latest()?, true);
            if self.kept.under_way().is_none() {
                turns.over();
            }
            Some(turns)
        };
        self.usage.turns.clone().or_else(latest)
    }

    /// The same, to be changed.
    fn turns_mut(&mut self) -> Option<&mut Turns> {
        self.usage.turns = self.turns();
        self.usage.turns.as_mut()
    }

    /// The requests to look for: none while there is nothing they would tell.
    pub fn wants(&self) -> Option<Wanted> {
        let turns = self.turns()?;
        let wanted = turns.is(self.kept.under_way()) || turns.is_open();
        wanted.then(|| Wanted {
            turns,
            after: self.usage.after.clone(),
        })
    }

    /// Takes in what was `found` of the requests `wanted`, but for those another hook took in meanwhile,
    /// and none where their turn is no longer the one under way or was not served. One that cannot be kept
    /// leaves the rest for the next hook.
    pub fn take(&mut self, scene: &Scene, wanted: &Wanted, found: Found) {
        let now = self.wants();
        let Some(now) = now.filter(|now| now.turns.since() == wanted.turns.since()) else {
            return;
        };
        let known = now.turns.turn();
        if known != wanted.turns.turn() && known != found.turn {
            return;
        }
        if let Some(turns) = self.turns_mut() {
            turns.saw(found.made, found.turn);
        }
        if !now.turns.is(self.kept.under_way()) {
            return;
        }
        let mut rows = found.rows.into_iter();
        if now.after != wanted.after {
            // What another hook took in is among these, or lies after them all.
            rows.by_ref().find(|row| row.place == now.after);
        }
        for row in rows {
            let kept = (row.request).map(|request| self.kept.requested(scene, &request));
            if kept.is_some_and(|kept| kept.is_err()) {
                return;
            }
            self.usage.after = row.place;
        }
    }

    /// Whether a prompt told of the session before.
    pub fn is_known(&self) -> bool {
        self.turns().is_some()
    }

    /// Keeps a prompt that came at the time `at`, where it gave one, whether or not Yard Client `served`
    /// it: the requests of one it did not are not those of the turn under way.
    pub fn prompted(&mut self, at: Option<&str>, served: bool) {
        if let Some(turns) = self.turns_mut() {
            turns.prompted(at, served);
        } else {
            self.usage.turns = at.map(|at| Turns::first(at, served));
        }
    }

    /// Keeps what a hook of the `event` at the time `at` says of the runtime's turns, once what it found
    /// is taken in.
    pub fn moved(&mut self, event: Event, at: Option<&str>) {
        match event {
            Event::Prompt => self.prompted(at, true),
            Event::Stop => {
                if let Some(turns) = self.turns_mut() {
                    turns.stopped(at);
                }
            }
            Event::SessionEnd => {
                if let Some(turns) = self.turns_mut() {
                    turns.over();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::{Actor, COPILOT, Scene};
    use super::{Found, State};

    #[test]
    fn a_hook_that_looked_before_another_told_the_turn_does_not_tell_it_otherwise() {
        let prompt = "2026-01-01T00:00:01.000Z";
        let turn = json!({"turn": {"id": prompt, "open": true}});
        let mut state: State = serde_json::from_value(turn).unwrap();
        let scene = Scene::new(&COPILOT, "s2", "/work", Actor::Main).unwrap();
        let wanted = state.wants().unwrap();
        for turn in [5, 6] {
            let found = Found {
                made: 1,
                turn: Some(turn),
                rows: Vec::new(),
            };
            state.take(&scene, &wanted, found);
            assert_eq!(state.wants().unwrap().turns.turn(), Some(5));
        }
    }
}
