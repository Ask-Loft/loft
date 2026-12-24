//! What the provider keeps of a session of either client: beside what every provider keeps, where its
//! main agent works, whose start said so and whether Yard Client waited then.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::usage::names_one;
use crate::yard::hosts::native::{Keeps, Kept, Request};
use crate::yard::hosts::translator::Scene;

/// What the provider keeps of a session.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    #[serde(flatten)]
    kept: Kept,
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
    /// Every turn before the latest: however old a prompt that is told of again is, it is known for one.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    past: BTreeSet<String>,
}

impl Keeps for State {
    fn kept(&self) -> &Kept {
        &self.kept
    }

    fn kept_mut(&mut self) -> &mut Kept {
        &mut self.kept
    }

    fn is_of(&self, session: &str) -> bool {
        self.foreground().is_none_or(|own| own == session)
    }

    /// A prompt told of again, however late, begins no turn: not the latest one once more, which has
    /// ended, nor one before it, which would end the turn under way and could count its usage again. Only
    /// a placeholder may name another turn each time.
    fn has_begun(&self, turn: &str) -> bool {
        if names_one(turn) {
            self.kept.latest() == Some(turn) || self.past.contains(turn)
        } else {
            self.kept.under_way() == Some(turn)
        }
    }

    fn heard(&mut self, scene: &Scene, begins: bool) {
        self.waits = false;
        if begins {
            self.works_in(Some(scene.dir()));
            let before = self.kept.latest().filter(|turn| names_one(turn));
            self.past.extend(before.map(str::to_owned));
        }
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

    /// Whether Yard Client waited to be asked when it last heard of the session.
    pub const fn waits(&self) -> bool {
        self.waits
    }

    /// Whether `turn` is under way since a prompt that Yard Client served.
    pub fn is_serving(&self, turn: Option<&str>) -> bool {
        turn.is_some() && self.kept.under_way() == turn
    }

    /// Takes in the groups of requests that `turn` took, as it ends in `scene`: none of a turn that another
    /// hook ended meanwhile.
    pub fn take_usage(&mut self, scene: &Scene, turn: Option<&str>, took: &[Request]) {
        if self.is_serving(turn) {
            for group in took {
                // Only a clock that does not read fails it, and that fails the turn's end after it too.
                let _ = self.kept.requested(scene, group);
            }
        }
    }

    pub fn works_in(&mut self, dir: Option<&str>) {
        self.dir = dir.map(str::to_owned);
    }
}
