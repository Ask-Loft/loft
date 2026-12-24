//! What a turn took, as its client says once it ends: the Agents Window in the `stop` itself, for all of the
//! turn's requests together, and the Terminal UI in a file of the session's in Grok's home, by model. Neither
//! tells of a request by itself, so each count is told of as a group's, and never made up from another.
//!
//! The file is the client's own and its layout is no contract, so nothing of it is trusted: it is found by the
//! session's id alone and never by a path a hook gives, read as it is up to a size, and taken only where it
//! names the session, holds the turn once and its counts agree. What cannot be read tells of no usage, and why
//! reaches no one.

use serde_json::{Value, json};

use super::{DESKTOP, TERMINAL, folder};
use crate::machine::environment::directory;
use crate::yard::hosts::native::report::is_name;
use crate::yard::hosts::native::{Fields, MOST, Request, request_id};
use crate::yard::hosts::translator::{Counters, Group};
use crate::yard::input;

/// The variable that names Grok's home, and that home in the person's own where it names none.
const HOME: &str = "GROK_HOME";
const DEFAULT_HOME: &str = ".grok";

/// The most bytes of the file: a hook's time is also the guards'.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// The most models one turn is told to have run on.
const MOST_MODELS: usize = 64;

/// How the Terminal UI begins the id of a turn it has no id of a prompt for.
const PLACEHOLDERS: [&str; 2] = ["failed:", "unfinished:"];

/// What a client says in place of a model: that it chose one, or that it knows none.
const UNNAMED: [&str; 4] = ["auto", "default", "headless", "unknown"];

/// Whether `turn` is the id of one turn alone, and no placeholder.
pub fn names_one(turn: &str) -> bool {
    !PLACEHOLDERS.iter().any(|none| turn.starts_with(none))
}

/// The model `name` names for certain.
fn model(name: &str) -> Option<String> {
    let stands_for_none = UNNAMED.iter().any(|none| name.eq_ignore_ascii_case(none));
    (is_name(name) && !stands_for_none).then(|| name.to_owned())
}

/// The count `value` is: a whole number that can be shown as it is.
fn count(value: &Value) -> Option<u64> {
    value.as_u64().filter(|count| *count <= MOST)
}

/// The group of requests that `id` tells from every other of the `host`'s `session`.
fn group(
    (host, session, id): (&str, &str, &Value),
    model: Option<String>,
    calls: Option<u64>,
    counters: Counters,
) -> Request {
    Request {
        id: request_id(host, session, &id.to_string()),
        at: None,
        model,
        counters,
        group: Some(Group { calls }),
    }
}

/// What `counts` come to: none where one of them is not known.
fn sum(mut counts: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    counts.try_fold(0_u64, |sum, count| sum.checked_add(count?))
}

/// The counts of tokens that `counters` hold.
const fn counted(counters: &Counters) -> [Option<u64>; 4] {
    let Counters {
        input,
        cache_read,
        cache_write,
        output,
    } = *counters;
    [input, cache_read, cache_write, output]
}

/// Whether any of `counts` counted something: a client may also say in zeros that it counted nothing.
fn any(counts: &[Option<u64>]) -> bool {
    counts.iter().flatten().any(|count| *count > 0)
}

/// What the turn `turn` of the Agents Window's `session` took, as its `stop` says, whose input holds what the
/// cache held. A count that is none is left out by itself; where more was cached than put in, nothing says
/// which of the two is wrong, and the output alone is taken.
pub fn stopped(stop: &Fields, session: &str, turn: &str) -> Vec<Request> {
    let count = |name: &str| stop.get(name).and_then(count);
    let output = count("output_tokens");
    let took = Counters {
        input: count("input_tokens"),
        cache_read: count("cache_read_tokens"),
        cache_write: count("cache_write_tokens"),
        output,
    };
    let took = took.uncached().unwrap_or(Counters {
        output,
        ..Counters::default()
    });
    let named = ["model_id", "model"].into_iter();
    let mut named = named.filter_map(|name| model(stop.get(name)?.as_str()?));
    let of = (DESKTOP, session, &json!([turn]));
    Vec::from_iter(any(&counted(&took)).then(|| group(of, named.next(), None, took)))
}

/// What the turn `turn` of the Terminal UI's `session` took, by model, as the client saved it.
pub fn saved(session: &str, turn: &str) -> Vec<Request> {
    let file = names_one(turn).then(|| file(session)).flatten();
    file.and_then(|file| groups(&file, session, turn))
        .unwrap_or_default()
}

/// The file of `session` in Grok's home, where one lies there and gives no field twice.
fn file(session: &str) -> Option<Value> {
    let home = directory(HOME, DEFAULT_HOME)?;
    let way = ["agent-host", "sessions", session];
    input::once(&folder::read(&home, &way, "usage.json", MOST_BYTES)?)
}

/// The groups of the requests `file` holds of the turn `turn` of `session`: none where it is another
/// session's, does not hold the turn once or holds counts that cannot be. The session's own totals are never
/// read. The turn's are where its models leave some of them out: they are then told of whole and of no model,
/// since what the models give would pass for all there was.
fn groups(file: &Value, session: &str, turn: &str) -> Option<Vec<Request>> {
    if file["sessionId"] != session {
        return None;
    }
    let mut own = (file["turns"].as_array()?.iter()).filter(|saved| saved["turnId"] == turn);
    let (Some(saved), None) = (own.next(), own.next()) else {
        return None;
    };
    let whole = Took::read(saved)?;
    let models = match &saved["modelUsage"] {
        Value::Null => Vec::new(),
        models => models.as_object()?.iter().collect(),
    };
    let shares = models.iter().map(|(_, share)| Took::read(share));
    let shares: Vec<Took> = shares.collect::<Option<_>>()?;
    if !whole.is_all_in(&shares)? || models.len() > MOST_MODELS {
        let whole = whole.or_sum_of(&shares)?;
        let told = whole
            .tells()
            .then(|| whole.group(session, &json!([turn]), None));
        return Some(Vec::from_iter(told));
    }
    if !shares.iter().any(Took::tells) {
        return Some(Vec::new());
    }
    // A model of which nothing is said is told of beside the others, whose counts are then not all.
    let told = models.iter().zip(shares);
    let told = told.filter(|(_, share)| !share.is_nothing());
    let told =
        told.map(|((name, _), share)| share.group(session, &json!([turn, name]), model(name)));
    Some(told.collect())
}

/// How many counts the Terminal UI gives of several requests, and the place of their number among them.
const COUNTS: usize = 7;
const CALLS: usize = 6;

/// What the Terminal UI counted of several requests, each count only where it gives it.
struct Took {
    /// The counts as they are given, in the order of [`Took::NAMES`].
    given: [Option<u64>; COUNTS],
    /// The least each of them can be by what the others say.
    least: [u64; COUNTS],
    counters: Counters,
}

impl Took {
    const NAMES: [&str; COUNTS] = [
        "inputTokens",
        "cachedReadTokens",
        "cacheCreationTokens",
        "outputTokens",
        "reasoningTokens",
        "totalTokens",
        "modelCalls",
    ];

    /// What `saved` gives: none where a count is none, or contradicts another.
    fn read(saved: &Value) -> Option<Self> {
        if !saved.is_null() && !saved.is_object() {
            return None;
        }
        let mut given = [None; COUNTS];
        for (given, name) in given.iter_mut().zip(Self::NAMES) {
            *given = match &saved[name] {
                Value::Null => None,
                value => Some(count(value)?),
            };
        }
        Self::of(given)
    }

    /// What was counted where the client gave the counts `given`: none where one contradicts another, also
    /// by the least it can be where others are left out.
    fn of(given: [Option<u64>; COUNTS]) -> Option<Self> {
        let [
            input,
            cache_read,
            cache_write,
            mut output,
            reasoning,
            total,
            calls,
        ] = given;
        let (read, write) = (cache_read.unwrap_or(0), cache_write.unwrap_or(0));
        let (told, thought) = (output.unwrap_or(0), reasoning.unwrap_or(0));
        // The client may count the reasoning within the output or beside it, as its total says.
        if let (Some(input), Some(_), Some(total)) = (input, output, total) {
            let spent = total.checked_sub(input)?;
            if spent != told + thought && (spent != told || thought > told) {
                return None;
            }
            output = Some(spent);
        }
        let least_input = input.unwrap_or(read + write);
        let least_total = least_input + told.max(thought);
        if total.is_some_and(|total| total < least_total) {
            return None;
        }
        let least_total = total.unwrap_or(least_total);
        if calls == Some(0) && least_total > 0 {
            return None;
        }
        let least_calls = calls.unwrap_or_else(|| u64::from(least_total > 0));
        let least = [
            least_input,
            read,
            write,
            told,
            thought,
            least_total,
            least_calls,
        ];
        let counters = Counters {
            input,
            cache_read,
            cache_write,
            output,
        };
        let counters = counters.uncached()?;
        Some(Self {
            given,
            least,
            counters,
        })
    }

    /// Whether `shares` tell of all that this does, so that nothing is lost by telling of them instead: none
    /// where they come to another count than is given, also by the least a count they leave out can be.
    fn is_all_in(&self, shares: &[Self]) -> Option<bool> {
        if shares.is_empty() {
            return Some(false);
        }
        for (at, whole) in self.given.iter().enumerate() {
            let Some(whole) = whole else { continue };
            let least = shares.iter().map(|share| share.least[at]);
            let least = least.fold(0, u64::saturating_add);
            let given = sum(shares.iter().map(|share| share.given[at]));
            if least > *whole || given.is_some_and(|given| given < *whole) {
                return None;
            }
        }
        let own = counted(&self.counters).into_iter().enumerate();
        let mut own = own.filter(|(_, whole)| whole.is_some());
        let tokens = own.all(|(at, whole)| {
            whole == sum(shares.iter().map(|share| counted(&share.counters)[at]))
        });
        let calls = self.given[CALLS];
        let calls = calls.is_none() || calls == sum(shares.iter().map(|share| share.given[CALLS]));
        Some(tokens && calls)
    }

    /// The same with what is left out as the sum of `shares`, where each of them gives it.
    fn or_sum_of(self, shares: &[Self]) -> Option<Self> {
        if shares.is_empty() {
            return Some(self);
        }
        let mut given = self.given;
        for (at, given) in given.iter_mut().enumerate() {
            let all = || sum(shares.iter().map(|share| share.given[at]));
            *given = given.or_else(all).filter(|count| *count <= MOST);
        }
        Self::of(given)
    }

    /// Whether anything was counted, the number of requests alone too.
    fn tells(&self) -> bool {
        any(&self.given)
    }

    /// Whether no request was made, or none that took anything.
    fn is_nothing(&self) -> bool {
        let [input, _, _, output, _, total, calls] = self.given;
        let zero = |count| count == Some(0);
        zero(calls) || (!self.tells() && (zero(total) || (zero(input) && zero(output))))
    }

    fn group(self, session: &str, id: &Value, model: Option<String>) -> Request {
        let of = (TERMINAL.host, session, id);
        group(of, model, self.given[CALLS], self.counters)
    }
}
