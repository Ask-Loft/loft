//! What the provider keeps of a session: beside what every provider keeps, which of the turn's requests
//! it has taken in, so that each is told of once however many hooks find it.

use serde::{Deserialize, Serialize};

use super::usage::{Row, Wanted};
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
    /// The last row taken in, in whatever turn: a turn told of again, once it ended, brings none back.
    after: i64,
    /// The turn the rest is said of, by the time of its prompt.
    since: String,
    /// The runtime's number of that turn, once a request told it.
    turn: Option<i64>,
    /// Whether a prompt Yard Client did not serve came since: the requests after it are not the turn's.
    left: bool,
}

impl Keeps for State {
    fn kept(&self) -> &Kept {
        &self.kept
    }

    fn kept_mut(&mut self) -> &mut Kept {
        &mut self.kept
    }
}

impl State {
    /// The requests to look for: none while no turn that its prompt's time names is under way.
    pub fn wants(&self) -> Option<Wanted> {
        let since = self.kept.under_way()?;
        let known = self.usage.since == since;
        (!(known && self.usage.left)).then(|| Wanted {
            since: since.to_owned(),
            turn: self.usage.turn.filter(|_| known),
            after: self.usage.after,
        })
    }

    /// Takes in the `rows` read for the turn that began at `since`, but for those another hook took in
    /// meanwhile, and all of them where that turn is no longer the one under way. One that cannot be kept
    /// leaves the rest for the next hook.
    pub fn take(&mut self, scene: &Scene, since: &str, rows: Vec<Row>) {
        let Some(wanted) = self.wants().filter(|wanted| wanted.since == since) else {
            return;
        };
        let own = |row: &Row| wanted.turn.is_none_or(|turn| turn == row.turn);
        let news = |row: &Row| own(row) && row.id > wanted.after;
        for row in rows.into_iter().filter(news) {
            let kept = (row.request).map(|request| self.kept.requested(scene, request));
            if kept.is_some_and(|kept| kept.is_err()) {
                return;
            }
            self.usage = Usage {
                after: row.id,
                since: since.to_owned(),
                turn: Some(row.turn),
                left: false,
            };
        }
    }

    /// Keeps that a prompt Yard Client does not serve came, whose requests are not those of the turn
    /// under way.
    pub fn leaves(&mut self) {
        if let Some(Wanted { since, turn, after }) = self.wants() {
            self.usage = Usage {
                after,
                since,
                turn,
                left: true,
            };
        }
    }
}
