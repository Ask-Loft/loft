//! Who a totals file's entry is of (the Features "See the tokens Yard Log took" and "Count what an
//! Assembly cost"): its session's main agent or a subagent. A T3 delegate is the main agent of its
//! session's totals file and a subagent of its launcher to the work, so the sums take it for a
//! subagent whose id is its session's: it is added to no main agent's row, and each row of it names
//! its launch.

use serde_json::{Value, json};
use yardlog::Delegate;

/// A subagent, by its session, its id and its type, with its launch where it is a T3 delegate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subagent {
    session: String,
    id: String,
    kind: String,
    launch: Option<Value>,
}

/// The launch that the totals file `file` names, where its session's main agent is a T3 delegate.
pub fn launch(file: &Value) -> Option<Value> {
    Delegate::read(&file["delegate"]).map(|delegate| delegate.json())
}

impl Subagent {
    /// The subagent that `entry` of the totals file `file` counts; none where that is a main agent.
    pub fn of(file: &Value, entry: &Value) -> Option<Self> {
        let session = file["session"].as_str().unwrap_or_default();
        match entry["agent"].as_str() {
            None | Some("main") => Delegate::read(&file["delegate"]).map(|delegate| Self {
                session: session.to_owned(),
                id: session.to_owned(),
                kind: delegate.kind().to_owned(),
                launch: Some(delegate.json()),
            }),
            Some(id) => Some(Self {
                session: session.to_owned(),
                id: id.to_owned(),
                kind: entry["type"].as_str().unwrap_or("subagent").to_owned(),
                launch: None,
            }),
        }
    }

    /// The type of subagent it is.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// What its rows are ordered by: its session, its id and its type.
    pub fn order(&self) -> (&str, &str, &str) {
        (&self.session, &self.id, &self.kind)
    }

    /// Names it in `row`.
    pub fn name(&self, row: &mut Value) {
        row["session"] = json!(self.session);
        row["agent"] = json!(self.id);
        row["type"] = json!(self.kind);
        if let Some(launch) = &self.launch {
            row["delegate"] = launch.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sums;
    use serde_json::{Value, json};

    fn counts(input: u64) -> Value {
        json!({ "input": input, "cacheRead": 0, "cacheWrite": 0, "output": 1 })
    }

    fn of(agent: &Value, input: u64, more: &Value) -> Value {
        let mut entry = counts(input);
        for (name, value) in [agent, more]
            .iter()
            .flat_map(|part| part.as_object().unwrap())
        {
            entry[name] = value.clone();
        }
        entry
    }

    /// The totals file of a session `id` that spent `input` as its main agent and 1 as its subagent
    /// `a1`, over the stage `shape`, and 5 before.
    fn file(id: &str, input: u64, delegate: Option<Value>) -> Value {
        let (main, sub) = (
            json!({"agent": "main"}),
            json!({"agent": "a1", "type": "Explore"}),
        );
        let model = json!({"model": "opus"});
        let mut file = json!({
            "format": "yardtokens/3", "host": "claude-code", "session": id,
            "tokens": counts(input + 1),
            "stages": [of(&json!({"stage": "shape"}), input + 1,
                &json!({"agents": [of(&main, input, &json!({})), of(&sub, 1, &json!({}))]}))],
            "agents": [of(&main, input, &model), of(&sub, 1, &model)],
            "before": [of(&main, 5, &model)],
        });
        if let Some(delegate) = delegate {
            file["delegate"] = delegate;
        }
        file
    }

    fn row<'a>(rows: &'a Value, agent: &str) -> &'a Value {
        let mut rows = rows.as_array().unwrap().iter();
        let found = rows.find(|row| row["agent"] == agent);
        found.unwrap_or_else(|| panic!("no row of {agent}"))
    }

    #[test]
    fn a_t3_delegate_is_summed_apart_by_its_session_and_launcher_and_never_as_a_main_agent() {
        let launch = json!({"launcher": {"host": "codex", "session": "s9"}, "role": "review"});
        let files = [
            file("s1", 10, None),
            file("child", 100, Some(launch.clone())),
        ];
        let sums = sums(&files, &[]);
        for rows in [&sums["agentsApart"], &sums["before"]] {
            let own = row(rows, "child");
            assert_eq!(
                (&own["type"], &own["session"]),
                (&json!("review"), &json!("child"))
            );
            assert_eq!(own["delegate"], launch);
            assert_eq!(row(rows, "main").get("delegate"), None);
        }
        assert_eq!(row(&sums["agentsApart"], "main")["tokens"]["input"], 10);
        assert_eq!(row(&sums["agentsApart"], "child")["tokens"]["input"], 100);
        assert_eq!(row(&sums["before"], "main")["tokens"]["input"], 5);
        let within = &sums["stages"][0]["agents"];
        assert_eq!(row(within, "child")["delegate"], launch);
        assert_eq!(row(within, "a1").get("delegate"), None);
        let by_model: Vec<&Value> = sums["agents"].as_array().unwrap().iter().collect();
        let who = |who: &str| by_model.iter().find(|row| row["who"] == who).unwrap();
        assert_eq!(who("main agent")["tokens"]["input"], 10);
        assert_eq!(who("review")["tokens"]["input"], 100);
        let sessions = sums["sessions"].as_array().unwrap();
        let session = |id: &str| sessions.iter().find(|row| row["session"] == id).unwrap();
        assert_eq!(session("child")["delegate"], launch);
        assert_eq!(session("s1").get("delegate"), None);
        assert_eq!(sums["all"]["input"], 112);
    }

    #[test]
    fn a_delegate_with_no_role_goes_by_that_name_and_says_where_its_launcher_is_not_known() {
        let files = [file("child", 7, Some(json!({"launcher": "unknown"})))];
        let sums = sums(&files, &[]);
        let own = row(&sums["agentsApart"], "child");
        assert_eq!(own["type"], "delegate");
        assert_eq!(own["delegate"], json!({"launcher": "unknown"}));
    }
}
