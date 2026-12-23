//! What a turn took, as its client says once it ends: the Agents Window in the `stop` itself, for all of the
//! turn's requests together, and the Terminal UI in a file of the session's in Grok's home, by model. Neither
//! tells of a request by itself, so each count is told of as a group's, and never made up from another.
//!
//! The file is the client's own and its layout is no contract, so nothing of it is trusted: it is found by the
//! session's id alone and never by a path a hook gives, read as it is up to a size, and taken only where it
//! names the session, holds the turn once and its counts agree. What cannot be read tells of no usage, and why
//! reaches no one.

use std::fs::File;
use std::io::Read as _;

use serde_json::{Value, json};

use super::{DESKTOP, TERMINAL};
use crate::machine::environment::directory;
use crate::yard::hosts::native::report::is_name;
use crate::yard::hosts::native::{Fields, MOST, Request, counters, request_id};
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

/// The model `name` names for certain.
fn model(name: &str) -> Option<String> {
    let stands_for_none = UNNAMED.iter().any(|none| name.eq_ignore_ascii_case(none));
    (is_name(name) && !stands_for_none).then(|| name.to_owned())
}

/// The count `value` is: a whole number that can be shown as it is.
fn count(value: &Value) -> Option<u64> {
    value.as_u64().filter(|count| *count <= MOST)
}

/// The group of requests that `id` tells from every other of the `host`'s `session`: none where nothing of it
/// was counted, which a client may also say in zeros.
fn group(
    (host, session, id): (&str, &str, &Value),
    model: Option<String>,
    calls: Option<u64>,
    counters: Counters,
) -> Option<Request> {
    let counted = [
        counters.input,
        counters.cache_read,
        counters.cache_write,
        counters.output,
    ];
    counted
        .iter()
        .flatten()
        .any(|count| *count > 0)
        .then(|| Request {
            id: request_id(host, session, &id.to_string()),
            at: None,
            model,
            counters,
            group: Some(Group { calls }),
        })
}

/// What the turn `turn` of the Agents Window's `session` took, as its `stop` says, whose input holds what the
/// cache held. A count that is none is left out by itself; where more was cached than put in, nothing says
/// which of the two is wrong, and the output alone is taken.
pub fn stopped(stop: &Fields, session: &str, turn: &str) -> Vec<Request> {
    let count = |name: &str| stop.get(name).and_then(count);
    let output = count("output_tokens");
    let counted = counters(Counters {
        input: count("input_tokens"),
        cache_read: count("cache_read_tokens"),
        cache_write: count("cache_write_tokens"),
        output,
    });
    let counted = counted.unwrap_or(Counters {
        output,
        ..Counters::default()
    });
    let named = ["model_id", "model"].into_iter();
    let mut named = named.filter_map(|name| model(stop.get(name)?.as_str()?));
    let of = (DESKTOP, session, &json!([turn]));
    Vec::from_iter(group(of, named.next(), None, counted))
}

/// What the turn `turn` of the Terminal UI's `session` took, by model, as the client saved it.
pub fn saved(session: &str, turn: &str) -> Vec<Request> {
    let named = !PLACEHOLDERS.iter().any(|none| turn.starts_with(none));
    let file = named.then(|| file(session)).flatten();
    file.and_then(|file| groups(&file, session, turn))
        .unwrap_or_default()
}

/// The file of `session` in Grok's home, where one lies there and gives no field twice.
fn file(session: &str) -> Option<Value> {
    let home = directory(HOME, DEFAULT_HOME)?.canonicalize().ok()?;
    let sessions = home.join("agent-host").join("sessions");
    let path = sessions.join(session).join("usage.json");
    // A link on the way could lead anywhere, and to open a pipe may wait for whoever writes to it.
    if path.canonicalize().ok()? != path || !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut text = Vec::new();
    let open = File::open(path).ok()?;
    open.take(MOST_BYTES + 1).read_to_end(&mut text).ok()?;
    let whole = u64::try_from(text.len()).is_ok_and(|size| size <= MOST_BYTES);
    whole.then(|| input::once(&text)).flatten()
}

/// The groups of the requests `file` holds of the turn `turn` of `session`: none where it is another
/// session's, does not hold the turn once or holds counts that cannot be. The session's own totals are never
/// read, nor are those of the turn beside its models' but to check them.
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
    if models.is_empty() {
        return Some(Vec::from_iter(whole.group(session, &json!([turn]), None)));
    }
    let shares = models.iter().map(|(_, share)| Took::read(share));
    let shares: Vec<Took> = shares.collect::<Option<_>>()?;
    if models.len() > MOST_MODELS || !whole.is_sum_of(&shares) {
        return None;
    }
    let groups = models.iter().zip(shares);
    let groups = groups
        .filter_map(|((name, _), share)| share.group(session, &json!([turn, name]), model(name)));
    Some(groups.collect())
}

/// What the Terminal UI counted of several requests, each count only where it gives it.
struct Took {
    /// The counts as they are given, in the order of [`Took::NAMES`].
    given: [Option<u64>; 7],
    counters: Counters,
}

impl Took {
    const NAMES: [&str; 7] = [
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
        let saved = saved.as_object()?;
        let mut given = [None; 7];
        for (given, name) in given.iter_mut().zip(Self::NAMES) {
            *given = match saved.get(name) {
                None | Some(Value::Null) => None,
                Some(value) => Some(count(value)?),
            };
        }
        let [tokens @ .., calls] = given;
        if calls == Some(0) && tokens.iter().flatten().any(|count| *count > 0) {
            return None;
        }
        let [input, cache_read, cache_write, mut output, reasoning, total] = tokens;
        // The client may count the reasoning within the output or beside it, as its total says.
        if let (Some(input), Some(told), Some(total)) = (input, output, total) {
            let mut outputs = [told, told + reasoning.unwrap_or(0)].into_iter();
            output = Some(outputs.find(|output| input + output == total)?);
        }
        let counters = counters(Counters {
            input,
            cache_read,
            cache_write,
            output,
        })?;
        Some(Self { given, counters })
    }

    /// Whether each count given is what `shares` come to, or no less where one of them leaves it out.
    fn is_sum_of(&self, shares: &[Self]) -> bool {
        self.given.iter().enumerate().all(|(at, whole)| {
            let counts = shares.iter().map(|share| share.given[at]);
            let sum: u64 = counts.clone().flatten().sum();
            let all = counts.into_iter().all(|count| count.is_some());
            whole.is_none_or(|whole| sum == whole || (!all && sum < whole))
        })
    }

    fn group(self, session: &str, id: &Value, model: Option<String>) -> Option<Request> {
        let of = (TERMINAL.host, session, id);
        let [.., calls] = self.given;
        group(of, model, calls, self.counters)
    }
}
