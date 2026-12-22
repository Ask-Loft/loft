//! What a session's requests made for an Assembly count toward on its line, beside their stage: by
//! cycle, by the task their agent had active, under no task where it had none, by gate round, and
//! under no gate where no round was open. A totals file holds them from `yardtokens/3`; one of an
//! older format holds none.

use std::collections::BTreeMap;

use loft_common::yaml::Out;
use serde_json::Value;

use crate::session::placed::{Placed, Round};
use crate::session::usage::Counts;

/// The counts by cycle, task and gate round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placing {
    cycles: BTreeMap<String, Counts>,
    tasks: BTreeMap<String, Counts>,
    no_task: Option<Counts>,
    rounds: BTreeMap<Round, Counts>,
    no_gate: Option<Counts>,
}

impl Placing {
    /// Counts `tokens` where `placed` puts them.
    pub fn add(&mut self, tokens: Counts, placed: &Placed) {
        self.cycles
            .entry(placed.cycle.clone())
            .or_default()
            .add(tokens);
        match &placed.task {
            Some(task) => self.tasks.entry(task.clone()).or_default().add(tokens),
            None => self.no_task.get_or_insert_default().add(tokens),
        }
        match &placed.round {
            Some(round) => self.rounds.entry(round.clone()).or_default().add(tokens),
            None => self.no_gate.get_or_insert_default().add(tokens),
        }
    }

    /// Adds every count of `other`, as the sums of several totals files do.
    pub fn add_all(&mut self, other: &Self) {
        for (cycle, tokens) in &other.cycles {
            self.cycles.entry(cycle.clone()).or_default().add(*tokens);
        }
        for (task, tokens) in &other.tasks {
            self.tasks.entry(task.clone()).or_default().add(*tokens);
        }
        for (round, tokens) in &other.rounds {
            self.rounds.entry(round.clone()).or_default().add(*tokens);
        }
        if let Some(tokens) = other.no_task {
            self.no_task.get_or_insert_default().add(tokens);
        }
        if let Some(tokens) = other.no_gate {
            self.no_gate.get_or_insert_default().add(tokens);
        }
    }

    /// The counts by cycle, by the cycle's key.
    #[must_use]
    pub const fn cycles(&self) -> &BTreeMap<String, Counts> {
        &self.cycles
    }

    /// The counts by task, by the task's key.
    #[must_use]
    pub const fn tasks(&self) -> &BTreeMap<String, Counts> {
        &self.tasks
    }

    /// The counts by gate round, in their order.
    #[must_use]
    pub const fn rounds(&self) -> &BTreeMap<Round, Counts> {
        &self.rounds
    }

    /// The counts under no task, where any were made.
    #[must_use]
    pub const fn no_task(&self) -> Option<Counts> {
        self.no_task
    }

    /// The counts under no gate, where any were made.
    #[must_use]
    pub const fn no_gate(&self) -> Option<Counts> {
        self.no_gate
    }

    /// Makes each count what `map` makes of it.
    pub fn map_counts(&mut self, map: &impl Fn(Counts) -> Counts) {
        self.no_task = self.no_task.map(map);
        self.no_gate = self.no_gate.map(map);
        let scopes = self
            .cycles
            .values_mut()
            .chain(self.tasks.values_mut())
            .chain(self.rounds.values_mut());
        for counts in scopes {
            *counts = map(*counts);
        }
    }

    /// Reads what [`Placing::fields`] wrote, from a totals file as JSON.
    #[must_use]
    pub fn read(file: &Value) -> Self {
        let items = |name: &str| file[name].as_array().cloned().unwrap_or_default();
        let keyed = |name: &str, key: &str| -> BTreeMap<String, Counts> {
            items(name)
                .iter()
                .filter_map(|item| {
                    Some((item[key].as_str()?.to_owned(), Counts::from_fields(item)))
                })
                .collect()
        };
        let rounds = items("rounds").into_iter().filter_map(|item| {
            let round = Round {
                gate: item["gate"].as_str()?.to_owned(),
                number: u32::try_from(item["round"].as_u64()?).ok()?,
            };
            Some((round, Counts::from_fields(&item)))
        });
        Self {
            cycles: keyed("cycles", "cycle"),
            tasks: keyed("tasks", "task"),
            no_task: file.get("noTask").map(Counts::from_fields),
            rounds: rounds.collect(),
            no_gate: file.get("noGate").map(Counts::from_fields),
        }
    }

    /// The fields a totals file holds them in: `cycles`, `tasks`, `noTask`, `rounds` and
    /// `noGate`, each where it holds a count.
    #[must_use]
    pub fn fields(&self) -> Vec<(&'static str, Out)> {
        let mut fields = Vec::new();
        let keyed = |list: &BTreeMap<String, Counts>, key: &'static str| {
            let items = list.iter().map(|(name, tokens)| {
                let mut fields = vec![(key, Out::Token(name.clone()))];
                fields.extend(tokens.fields());
                Out::Mapping(fields)
            });
            Out::Sequence(items.collect())
        };
        if !self.cycles.is_empty() {
            fields.push(("cycles", keyed(&self.cycles, "cycle")));
        }
        if !self.tasks.is_empty() {
            fields.push(("tasks", keyed(&self.tasks, "task")));
        }
        let no_task = self.no_task.map(Counts::fields).unwrap_or_default();
        if !no_task.is_empty() {
            fields.push(("noTask", Out::Mapping(no_task)));
        }
        if !self.rounds.is_empty() {
            let rounds = self.rounds.iter().map(|(round, tokens)| {
                let mut fields = vec![
                    ("gate", Out::Token(round.gate.clone())),
                    ("round", Out::Integer(u64::from(round.number))),
                ];
                fields.extend(tokens.fields());
                Out::Mapping(fields)
            });
            fields.push(("rounds", Out::Sequence(rounds.collect())));
        }
        let no_gate = self.no_gate.map(Counts::fields).unwrap_or_default();
        if !no_gate.is_empty() {
            fields.push(("noGate", Out::Mapping(no_gate)));
        }
        fields
    }
}
