//! A main Assembly's tokens for its whole intent (the Feature "Count what an Assembly cost"): the
//! main's own sums, and those of each sub-assembly that started, shipped and dropped ones
//! included, each apart. A sub-assembly's requests are counted in its own Yard Log's totals files
//! and never in its main's, so the whole intent's total adds them up with each request counted
//! once. A sub-assembly is summed from its own Yard Log in the worktree on its branch, as the list
//! of the split finds it; else, once shipped, from the record of what it took that the Yard home
//! keeps; else it is named as left out, and the total is partial. A main's task for a
//! sub-assembly takes the sub-assembly's total, so the main's own sums by task leave that task
//! out, and the main's own requests made toward it count under no task.

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::record::body::Body;
use yardlog::session::usage::Counts;

/// What a started sub-assembly's tokens were read from.
pub enum Counted {
    /// The token sums of its own Yard Log, as the page server sums any Yard Log's.
    Tree(Value),
    /// The four counts of the record the Yard home keeps of it, shipped.
    Shipped(Counts),
    /// Nothing that could be read.
    Unread,
}

/// A main's split as its whole intent counts it: the key of its task for each sub-assembly, by
/// the sub-assembly's number, and each started sub-assembly by its number and its name, with what
/// its tokens were read from.
pub struct Split {
    tasks: Vec<(u32, String)>,
    subs: Vec<(u32, String, Counted)>,
}

impl Split {
    /// The split of the main Assembly `main`, no sub-assembly of it counted yet.
    pub fn of(main: &YardLog) -> Self {
        let tasks = main
            .blocks()
            .filter_map(|block| match &block.current().body {
                Body::Task(task) => {
                    Some((task.sub_assembly.as_ref()?.number, block.key.to_string()))
                }
                _ => None,
            });
        Self {
            tasks: tasks.collect(),
            subs: Vec::new(),
        }
    }

    /// Counts the started sub-assembly `number`, named `name`, as `counted` gives its tokens.
    pub fn count(&mut self, number: u32, name: &str, counted: Counted) {
        self.subs.push((number, name.to_owned(), counted));
    }

    /// Puts into `sums`, the main's own token sums, its whole intent's as `intent`, with each
    /// started sub-assembly apart, and leaves out of its sums by task each task for a
    /// sub-assembly.
    pub fn put(&self, sums: &mut Value) {
        leave_out(sums, &self.tasks);
        let mut whole = counts_of(&sums["all"]);
        let (mut rows, mut unread) = (Vec::new(), Vec::new());
        for (number, name, counted) in &self.subs {
            let mut row = json!({ "number": number, "name": name });
            if let Some((_, task)) = self.tasks.iter().find(|(of, _)| of == number) {
                row["task"] = json!(task);
            }
            match counted {
                Counted::Tree(its) => {
                    whole.add(counts_of(&its["all"]));
                    tree_row(&mut row, its);
                }
                Counted::Shipped(counts) => {
                    whole.add(*counts);
                    row["from"] = json!("shipped");
                    row["tokens"] = counts.json();
                }
                Counted::Unread => {
                    unread.push(json!({ "number": number, "name": name }));
                    continue;
                }
            }
            rows.push(row);
        }
        let mut intent = json!({
            "tokens": whole.json(),
            "counted": whole.measured(),
            "subAssemblies": rows,
        });
        if !unread.is_empty() {
            intent["partial"] = json!(true);
            intent["unread"] = Value::Array(unread);
        }
        sums["intent"] = intent;
    }
}

/// Fills `row` with what a sub-assembly's own sums `its` give: its total, and its sums by stage,
/// by session and by agent.
fn tree_row(row: &mut Value, its: &Value) {
    row["from"] = json!("tree");
    row["tokens"] = counts_of(&its["all"]).json();
    let stages = (its["stages"].as_array().into_iter().flatten())
        .map(|stage| json!({ "stage": stage["stage"], "tokens": stage["tokens"] }));
    row["stages"] = Value::Array(stages.collect());
    row["sessions"] = its["sessions"].clone();
    row["agents"] = its["agentsApart"].clone();
}

/// Takes out of `sums`' sums by task each of `tasks` for a sub-assembly, adding what the main's
/// own requests counted toward it to those under no task.
fn leave_out(sums: &mut Value, tasks: &[(u32, String)]) {
    let mut no_task = counts_of(&sums["noTask"]);
    let Some(list) = sums["tasks"].as_array_mut() else {
        return;
    };
    let mut moved = false;
    list.retain(|entry| {
        let for_sub =
            (entry["task"].as_str()).is_some_and(|key| tasks.iter().any(|(_, task)| task == key));
        if for_sub {
            no_task.add(counts_of(&entry["tokens"]));
            moved = true;
        }
        !for_sub
    });
    if moved {
        sums["noTask"] = no_task.json();
    }
}

/// The counts `value` gives, none where it gives none, as the sums give `{}` for no request.
fn counts_of(value: &Value) -> Counts {
    if value.as_object().is_none_or(Map::is_empty) {
        Counts::default()
    } else {
        Counts::from_fields(value)
    }
}
