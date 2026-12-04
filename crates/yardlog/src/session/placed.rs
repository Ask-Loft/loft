//! Where a request made for an Assembly counts on its line, beside its stage (the Feature "Count
//! what an Assembly cost"): the cycle it was made in, the task its agent had active, and the open
//! round of the gate of the cycle's station.

use serde_json::{Value, json};

/// The round of a gate a request counts toward: the gate, and the number of the version of its
/// block the round closes as once the agent sends it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Round {
    pub gate: String,
    pub number: u32,
}

/// Where a request made for an Assembly counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The key of the cycle it was made in.
    pub cycle: String,
    /// The key of the task its agent had active, where it had one.
    pub task: Option<String>,
    /// The round it counts toward, where the cycle's station has a gate whose round is open.
    pub round: Option<Round>,
}

impl Placed {
    /// Reads what [`Placed::json`] wrote, where it names a cycle.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let round = value.get("round").and_then(|round| {
            Some(Round {
                gate: round["gate"].as_str()?.to_owned(),
                number: u32::try_from(round["number"].as_u64()?).ok()?,
            })
        });
        Some(Self {
            cycle: value["cycle"].as_str()?.to_owned(),
            task: value["task"].as_str().map(str::to_owned),
            round,
        })
    }

    /// The placement as an event's line keeps it.
    #[must_use]
    pub fn json(&self) -> Value {
        let mut placed = json!({ "cycle": self.cycle });
        if let Some(task) = &self.task {
            placed["task"] = json!(task);
        }
        if let Some(round) = &self.round {
            placed["round"] = json!({ "gate": round.gate, "number": round.number });
        }
        placed
    }
}
