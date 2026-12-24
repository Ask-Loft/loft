//! The file in which the Terminal UI saves what a session's turns took, laid out as the contract with the
//! real client finds it.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::common::yard::events::merged;

/// The model a test's turns ran on where it names no other.
pub const MODEL: &str = "a-model";

/// The file of one session.
pub struct Store {
    session: String,
    pub path: PathBuf,
}

/// What `calls` requests took together, by the client's own names.
pub fn took([input, read, write, output]: [u64; 4], calls: u64) -> Value {
    json!({"inputTokens": input, "outputTokens": output, "cachedReadTokens": read,
        "cacheCreationTokens": write, "reasoningTokens": 0, "totalTokens": input + output,
        "modelCalls": calls})
}

/// What a model's requests took, by its name, their counts and how many they were.
pub type Share = (String, [u64; 4], u64);

/// What the requests of the model `name` took.
pub fn model(name: &str, counts: [u64; 4], calls: u64) -> Share {
    (name.to_owned(), counts, calls)
}

/// What `models` took together.
pub fn sum(models: &[Share]) -> [u64; 4] {
    let mut all = [0; 4];
    for (_, counts, _) in models {
        for (sum, count) in all.iter_mut().zip(counts) {
            *sum += count;
        }
    }
    all
}

/// The turn `id`, whose requests `models` answered.
pub fn turn(id: &str, models: &[Share]) -> Value {
    let calls = models.iter().map(|(_, _, calls)| calls).sum();
    let by_model: serde_json::Map<_, _> = (models.iter())
        .map(|(name, counts, calls)| (name.clone(), took(*counts, *calls)))
        .collect();
    let own = json!({"turnNumber": 1, "endedAt": "2026-01-01T00:00:01.000000+00:00", "turnId": id,
        "turnCount": 1, "primaryModelId": models.first().map(|(name, ..)| name),
        "modelUsage": by_model});
    merged(took(sum(models), calls), &own)
}

impl Store {
    /// The file of `session` in the person's own Grok home.
    pub fn of(yard: &Yard, session: &str) -> Self {
        Self::in_home(&yard.scratch.home().join(".grok"), session)
    }

    pub fn in_home(home: &Path, session: &str) -> Self {
        let dir = home.join("agent-host/sessions").join(session);
        fs::create_dir_all(&dir).unwrap();
        Self {
            session: session.to_owned(),
            path: dir.join("usage.json"),
        }
    }

    /// Saves `turns`, and the session's own totals, which hold more than they do.
    pub fn saves(&self, turns: &[Value]) {
        self.writes(&json!({"sessionId": self.session,
            "updatedAt": "2026-01-01T00:00:01.000000+00:00",
            "session": took([90_000, 0, 0, 9_000], 90), "turns": turns}));
    }

    pub fn writes(&self, whole: &Value) {
        fs::write(&self.path, serde_json::to_string_pretty(whole).unwrap()).unwrap();
    }
}
