//! Which of the runtime's turns is the latest one a prompt began. The runtime numbers its turns in their
//! order and no hook gives the number. A turn is known by its first request, but one that was interrupted
//! before that may still make it once the next prompt came. The latest turn is then told only once as many
//! turns made a request as it may be among: the last of them is the latest.

use serde::{Deserialize, Serialize};

/// The latest turn of a session, and the turns before it whose first request may yet come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turns {
    /// The time of the latest prompt, which names the turn.
    since: String,
    /// The time of the prompt that began the first of the turns the latest is among.
    from: String,
    /// How many turns the latest is among, itself one of them.
    among: u32,
    /// The most of them that were seen to have made a request.
    made: u32,
    /// The runtime's number of the latest, once a request told it.
    turn: Option<i64>,
    /// Whether the latest came to its end, and not by an interruption, which no hook tells of.
    ended: bool,
    /// Whether Yard Client served the latest prompt: the requests of one it did not are not told of.
    served: bool,
}

impl Turns {
    /// The turn whose prompt came at `since`, with none before it to tell it from.
    pub fn first(since: &str, served: bool) -> Self {
        Self {
            since: since.to_owned(),
            from: since.to_owned(),
            among: 1,
            made: 0,
            turn: None,
            ended: false,
            served,
        }
    }

    pub fn since(&self) -> &str {
        &self.since
    }

    pub fn from(&self) -> &str {
        &self.from
    }

    pub const fn among(&self) -> u32 {
        self.among
    }

    pub const fn turn(&self) -> Option<i64> {
        self.turn
    }

    /// Whether the turn under way, which the prompt at `under_way` began, is the latest and is served.
    pub fn is(&self, under_way: Option<&str>) -> bool {
        self.served && !self.ended && under_way == Some(self.since())
    }

    /// Whether it is yet to be seen which turns made a request, whoever served the latest.
    pub const fn is_open(&self) -> bool {
        !self.ended && self.among > 1 && self.turn.is_none()
    }

    /// The latest's number, by the turns that `made` a request since the first it is among, the latest
    /// first, each with whether it made one before the latest prompt: none where one of them is missing,
    /// where there are more than prompts were heard, or where the last did.
    pub fn latest(&self, made: &[(i64, bool)]) -> Option<i64> {
        let (turn, before) = made.first()?;
        let whole = u32::try_from(made.len()) == Ok(self.among);
        (whole && !before).then_some(*turn)
    }

    /// Keeps that `made` turns were seen to have made a request, the latest of them the runtime's turn
    /// `turn` where that could be told.
    pub fn saw(&mut self, made: u32, turn: Option<i64>) {
        self.made = self.made.max(made);
        self.turn = turn.or(self.turn);
    }

    /// Whether no request of the latest or of a turn before it can be the first of its turn any more: the
    /// latest made one, or it ended while no more turns before it than were seen are left.
    const fn is_settled(&self) -> bool {
        self.turn.is_some() || (self.ended && self.made + 1 >= self.among)
    }

    /// Whether the prompt that came at the time `at` is told of again, and begins no turn: it is no later than
    /// the latest, whether or not that one's turn has ended.
    pub fn has_begun(&self, at: &str) -> bool {
        at <= self.since()
    }

    /// Takes in a prompt that came at the time `at`, where it gave one, unless its turn [has
    /// begun](Self::has_begun).
    pub fn prompted(&mut self, at: Option<&str>, served: bool) {
        let Some(at) = at else {
            // Nothing names the turn it began: no request is told of in it, and the next is told from it too.
            self.among = self.among.saturating_add(1);
            self.turn = None;
            self.ended = false;
            self.served = false;
            return;
        };
        if self.has_begun(at) {
            return;
        }
        if self.is_settled() {
            *self = Self::first(at, served);
            return;
        }
        // One that came to its end made all of its requests: the new turn takes its place.
        self.among = self.among.saturating_add(u32::from(!self.ended));
        at.clone_into(&mut self.since);
        self.ended = false;
        self.served = served;
    }

    /// Takes in that a turn came to its end at the time `at`: the latest, unless its prompt came later.
    pub fn stopped(&mut self, at: Option<&str>) {
        self.ended |= at.is_some_and(|at| at > self.since());
    }

    /// Takes in that the session ended, with every request that was under way.
    pub const fn over(&mut self) {
        self.ended = true;
        self.among = 1;
    }
}
