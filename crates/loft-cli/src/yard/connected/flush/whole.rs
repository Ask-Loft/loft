//! The one result of a flush over every address it sends to: what `loft yard flush` prints.

use serde_json::{Value, json};
use yardlog::Time;

use super::sending::Flushed;
use super::settle::Failed;
use crate::escaped::Escaped;
use crate::finish::Finished;
use crate::json;
use crate::out::{errln, outln};
use crate::yard::failure;

const SCHEMA: &str = "loft-yard-flush/1";

/// The outcomes an address may come to: the first that one came to is the run's.
const ORDER: [&str; 5] = ["busy", "failed", "paused", "sent", "empty"];

/// What a run did over all its addresses.
pub(super) struct Whole {
    pub outcome: &'static str,
    /// The addresses, written escaped, in the order the run sent to them.
    addresses: Vec<String>,
    sent: usize,
    remaining: usize,
    later: usize,
    skipped: usize,
    dead: usize,
    /// The earliest time a run may make a request to an address left waiting, in seconds: none
    /// where it may make one at once.
    not_before: Option<u64>,
    failed: Vec<Failed>,
}

impl Whole {
    /// The result of a run that reached no address, with `failed`, why it did not, where it failed.
    pub fn nowhere(outcome: &'static str, failed: Option<Failed>) -> Self {
        Self {
            outcome,
            failed: failed.into_iter().collect(),
            ..Self::of(Vec::new())
        }
    }

    /// The result of a run that came to `each` at each address. Where there is more than one, an
    /// error names the address it is about.
    pub fn of(each: Vec<(String, Flushed)>) -> Self {
        let outcome = ORDER
            .into_iter()
            .find(|outcome| each.iter().any(|(_, flushed)| flushed.outcome == *outcome))
            .unwrap_or("empty");
        let sum = |count: fn(&Flushed) -> usize| each.iter().map(|(_, one)| count(one)).sum();
        let mut whole = Self {
            outcome,
            addresses: Vec::new(),
            sent: sum(|one| one.sent),
            remaining: sum(Flushed::remaining),
            later: sum(Flushed::later),
            // Each address's survey sees every entry of a newer format.
            skipped: each.iter().map(|(_, one)| one.skipped).max().unwrap_or(0),
            dead: sum(|one| one.dead),
            not_before: not_before(&each),
            failed: Vec::new(),
        };
        let several = each.len() > 1;
        for (endpoint, flushed) in each {
            let address = Escaped(&endpoint).to_string();
            whole
                .failed
                .extend(flushed.failed.into_iter().map(|failed| Failed {
                    why: if several {
                        format!("{address}: {}", failed.why)
                    } else {
                        failed.why
                    },
                    ..failed
                }));
            whole.addresses.push(address);
        }
        whole
    }

    /// The result with `failed`, which is about no one address.
    pub fn failing(mut self, failed: Failed) -> Self {
        self.outcome = "failed";
        self.failed.push(failed);
        self
    }

    /// Prints the result, as JSON where `as_json`, and gives what the command ends with.
    pub fn report(&self, as_json: bool) -> Finished {
        let errors = self.errors();
        let finished = if errors.is_empty() {
            Finished::success(self.outcome)
        } else {
            Finished::with(std::process::ExitCode::FAILURE, self.outcome, &errors)
        };
        if as_json {
            json::print(&json::result(SCHEMA, self.outcome, self.fields(), errors));
        } else if errors.is_empty() {
            outln!("{}", self.line());
        } else {
            errln!("{}", self.line());
        }
        finished
    }

    /// What the result counts, and the time it gives, as its document holds them.
    pub fn fields(&self) -> Value {
        json!({
            "sent": self.sent,
            "remaining": self.remaining,
            "later": self.later,
            "skipped": self.skipped,
            "dead": self.dead,
            "notBefore": self.time().map(|time| time.to_string()),
        })
    }

    /// Each error of the result, as its document holds it.
    pub fn errors(&self) -> Vec<Value> {
        self.failed
            .iter()
            .map(|failed| failure::error(failed.kind.name(), &failed.why))
            .collect()
    }

    fn time(&self) -> Option<Time> {
        Time::from_unix_seconds(self.not_before?).ok()
    }

    /// The result as a person reads it.
    pub fn line(&self) -> String {
        let to = self.addresses.join(", ");
        let mut line = match self.outcome {
            "off" => return "off: there is no Yard Server to send to.".to_owned(),
            "busy" => {
                return format!(
                    "busy: another flush sends to Yard Server at {to}; {} remaining.",
                    self.remaining
                );
            }
            outcome if self.addresses.is_empty() => format!("{outcome}:"),
            outcome => format!(
                "{outcome} to Yard Server at {to}: {} sent, {} remaining, {} later, {} skipped, \
                 {} moved into dead/.",
                self.sent, self.remaining, self.later, self.skipped, self.dead
            ),
        };
        if let Some(time) = self.time() {
            line = format!("{line} No request before {time}.");
        }
        for failed in &self.failed {
            line = format!("{line} {}.", failed.why);
        }
        line
    }
}

/// The earliest time a run may make a request to an address of `each` left with an entry it would
/// send, and none where one of them is not paused. Where none is left with one, the earliest of the
/// pauses still holds for whoever starts the next run.
fn not_before(each: &[(String, Flushed)]) -> Option<u64> {
    let waiting = each.iter().filter(|(_, one)| one.remaining() > 0);
    let pauses: Vec<Option<u64>> = waiting.map(|(_, one)| one.not_before).collect();
    if pauses.is_empty() {
        each.iter().filter_map(|(_, one)| one.not_before).min()
    } else {
        pauses
            .into_iter()
            .collect::<Option<Vec<u64>>>()?
            .into_iter()
            .min()
    }
}
