//! The events an adapter has yet to post, kept in its session's state so that a hook never waits
//! on the page server to keep one. A batch being posted is held apart from the events that come
//! meanwhile: a crash leaves it to be posted again, and one whose events are identified is posted
//! again byte for byte, so that a page server that kept it before its answer was lost keeps it
//! once.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::receipt::Untaken;

/// The most events that wait: past it the oldest are dropped, and their number is reported.
const MOST: usize = 1000;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outbox {
    pub events: Vec<Value>,
    pub dropped: u64,
    pub in_flight: Vec<Value>,
    pub in_flight_dropped: u64,
}

impl Outbox {
    pub fn keep(&mut self, events: Vec<Value>) {
        self.events.extend(events);
        self.trim();
    }

    pub fn trim(&mut self) {
        let over = self.events.len().saturating_sub(MOST);
        self.events.drain(..over);
        self.dropped += over as u64;
    }

    /// Every event held, the batch being posted first.
    pub fn each_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.in_flight.iter_mut().chain(&mut self.events)
    }

    /// The batch to post next: one whose post was never answered, or else every event that waits,
    /// held as in flight until [`Self::settle`]. None where nothing waits.
    pub fn detach(&mut self) -> Option<Vec<Value>> {
        if self.in_flight.is_empty() {
            if self.events.is_empty() {
                return None;
            }
            self.in_flight = std::mem::take(&mut self.events);
            self.in_flight_dropped = std::mem::take(&mut self.dropped);
            if self.in_flight_dropped > 0 {
                self.in_flight[0]["dropped"] = json!(self.in_flight_dropped);
            }
        }
        Some(self.in_flight.clone())
    }

    /// Lets go of the batch in flight where the page server `accepted` it. Otherwise it is posted
    /// again: an identified payload survives a lost acknowledgment byte for byte, including its
    /// drop report, and any other goes back ahead of the newer events.
    pub fn settle(&mut self, accepted: bool) {
        if !accepted {
            let identified = |event: &Value| event.get("eventId").is_some();
            if self.in_flight.iter().any(identified) {
                return;
            }
            let mut restored = std::mem::take(&mut self.in_flight);
            restored.append(&mut self.events);
            self.events = restored;
            self.dropped += self.in_flight_dropped;
            self.trim();
        }
        self.in_flight.clear();
        self.in_flight_dropped = 0;
    }

    /// Lets go of the batch in flight but for what the page server has yet to take of it, by its
    /// receipt: that is posted again first, in order and byte for byte. An event it never takes is
    /// let go as well, and counted as dropped with those it told of.
    pub fn settle_by(&mut self, untaken: &Untaken) {
        let told = |event: &Value| event["dropped"].as_u64().unwrap_or(0);
        for (place, event) in std::mem::take(&mut self.in_flight).into_iter().enumerate() {
            if untaken.never.contains(&place) {
                self.dropped += 1 + told(&event);
            } else if untaken.again.contains(&place) {
                self.in_flight.push(event);
            }
        }
        self.in_flight_dropped = self.in_flight.iter().map(told).sum();
    }
}
