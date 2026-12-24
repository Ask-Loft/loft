//! An Assembly's token sums by where its requests lay on its line (the Feature "Count what an
//! Assembly cost"): by cycle, by task and under no task, by gate round and under no gate; and, by
//! the Assembly's [`Layout`], by station, each the sum of its cycles, by gate, each the sum of its
//! rounds, and by spec node through the nodes each task serves. A node's sum overlaps another's
//! wherever a task serves both, so the nodes' sums are never added up. A totals file of an older
//! format holds none of them.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::record::body::Body;
use yardlog::session::totals::placing::Placing as Counted;
use yardlog::session::usage::Counts;

use super::{add_to, array};

/// The sums by cycle, task and gate round.
#[derive(Default)]
pub struct Placing(Counted);

impl Placing {
    /// Adds what the totals file `file`, as JSON, holds by cycle, task and gate round.
    pub fn add(&mut self, file: &Value) {
        self.0.add_all(&Counted::read(file));
    }

    /// Writes the sums into `sums`: `cycles`, `tasks` and `rounds` in the order of their keys,
    /// `noTask` and `noGate`; and `stations`, `gates` and `nodes`, which [`Layout::fill`] fills.
    pub fn json(self, sums: &mut Value) {
        let keyed = |list: &BTreeMap<String, Counts>, name: &str| -> Vec<Value> {
            list.iter()
                .map(|(key, counts)| json!({ name: key, "tokens": counts.json() }))
                .collect()
        };
        let sum = |counts: Option<Counts>| counts.map_or_else(|| json!({}), Counts::json);
        sums["cycles"] = json!(keyed(self.0.cycles(), "cycle"));
        sums["tasks"] = json!(keyed(self.0.tasks(), "task"));
        sums["noTask"] = sum(self.0.no_task());
        let rounds = self.0.rounds().iter().map(|(round, counts)| {
            json!({ "gate": round.gate, "round": round.number, "tokens": counts.json() })
        });
        sums["rounds"] = Value::Array(rounds.collect());
        sums["noGate"] = sum(self.0.no_gate());
        for name in ["stations", "gates", "nodes"] {
            sums[name] = json!([]);
        }
    }
}

/// What the sums by station, gate and spec node are read along: each cycle's station, the
/// stations and the gates of the line in its order, and the spec nodes each task serves. A plain
/// Yard Log's is empty.
#[derive(Default)]
pub struct Layout {
    stations: Vec<String>,
    gates: Vec<String>,
    cycles: BTreeMap<String, String>,
    serving: BTreeMap<String, Vec<String>>,
}

impl Layout {
    /// The layout of `log`.
    #[must_use]
    pub fn of(log: &YardLog) -> Self {
        let serving = log
            .blocks()
            .filter_map(|block| match &block.current().body {
                Body::Task(task) if !task.serves.is_empty() => Some((
                    block.key.to_string(),
                    task.serves.iter().map(ToString::to_string).collect(),
                )),
                _ => None,
            })
            .collect();
        let Some(assembly) = log.assembly() else {
            return Self {
                serving,
                ..Self::default()
            };
        };
        let line = &assembly.line.stations;
        Self {
            stations: line.iter().map(|station| station.id.to_string()).collect(),
            gates: (line.iter().filter_map(|station| station.gate.as_ref()))
                .map(|gate| gate.id().to_string())
                .collect(),
            cycles: (assembly.cycles.iter())
                .map(|cycle| (cycle.key.to_string(), cycle.station.to_string()))
                .collect(),
            serving,
        }
    }

    /// Fills the sums' `stations`, each the sum of its cycles, and `gates`, each the sum of its
    /// rounds, both in the order of the line; and `nodes`, where each task's sum counts toward
    /// each node it serves.
    pub fn fill(&self, sums: &mut Value) {
        let mut stations: Vec<(String, Counts)> = Vec::new();
        for cycle in array(sums, "cycles") {
            let station = cycle["cycle"].as_str().and_then(|key| self.cycles.get(key));
            if let Some(station) = station {
                add_to(
                    &mut stations,
                    station,
                    Counts::from_fields(&cycle["tokens"]),
                );
            }
        }
        let mut gates: Vec<(String, Counts)> = Vec::new();
        for round in array(sums, "rounds") {
            if let Some(gate) = round["gate"].as_str() {
                add_to(&mut gates, gate, Counts::from_fields(&round["tokens"]));
            }
        }
        let mut nodes: Vec<(String, Counts)> = Vec::new();
        for task in array(sums, "tasks") {
            let Some(nodes_of) = task["task"].as_str().and_then(|key| self.serving.get(key)) else {
                continue;
            };
            for node in nodes_of {
                add_to(&mut nodes, node, Counts::from_fields(&task["tokens"]));
            }
        }
        nodes.sort_by(|a, b| a.0.cmp(&b.0));
        sums["stations"] = in_order(stations, &self.stations, "station");
        sums["gates"] = in_order(gates, &self.gates, "gate");
        sums["nodes"] = in_order(nodes, &[], "node");
    }
}

/// `sums` as a list of `{ name: key, tokens }`, in the order of `order` where it names their
/// keys, and those it does not name after them in their own order.
fn in_order(mut sums: Vec<(String, Counts)>, order: &[String], name: &str) -> Value {
    let place = |key: &str| {
        order
            .iter()
            .position(|each| each == key)
            .unwrap_or(order.len())
    };
    sums.sort_by_key(|(key, _)| place(key));
    let entries = sums
        .iter()
        .map(|(key, counts)| json!({ name: key, "tokens": counts.json() }));
    Value::Array(entries.collect())
}
