//! T3 delegates in the token sums (the Features "See the tokens Yard Log took" and "Count what an
//! Assembly cost"). A delegate is the main agent of its session's totals file and a subagent of its
//! launcher to the work, so the sums take it for a subagent whose id is its session's: it is added
//! to no main agent's row, and each row of it names its launch.

use serde_json::{Value, json};
use yardlog::Delegate;

/// The totals file `file` with its session's main agent as a subagent, where that is a T3 delegate.
pub fn as_subagent(file: &Value) -> Value {
    let mut file = file.clone();
    let Some(delegate) = Delegate::read(&file["delegate"]) else {
        return file;
    };
    let session = file["session"].clone();
    let rename = |agents: &mut Value| {
        for agent in agents.as_array_mut().into_iter().flatten() {
            // An entry of what was spent before names no agent where it is the main one's.
            if agent.get("agent").is_none_or(|agent| agent == "main") {
                agent["agent"] = session.clone();
                agent["type"] = json!(delegate.kind());
            }
        }
    };
    for field in ["agents", "before"] {
        rename(&mut file[field]);
    }
    for stage in file["stages"].as_array_mut().into_iter().flatten() {
        rename(&mut stage["agents"]);
    }
    file
}

/// Names in `sums` the launch of each T3 delegate among `files`, in each row that is its own or its
/// session's.
pub fn name(sums: &mut Value, files: &[Value]) {
    let launches: Vec<(&Value, Value)> = files
        .iter()
        .filter_map(|file| Some((&file["session"], Delegate::read(&file["delegate"])?.json())))
        .collect();
    if launches.is_empty() {
        return;
    }
    let named = |rows: &mut Value, own: fn(&Value) -> bool| {
        for row in rows.as_array_mut().into_iter().flatten() {
            let launch = launches
                .iter()
                .find(|(session, _)| **session == row["session"]);
            if let Some((_, launch)) = launch.filter(|_| own(row)) {
                row["delegate"] = launch.clone();
            }
        }
    };
    let itself = |row: &Value| row["agent"] == row["session"];
    named(&mut sums["agentsApart"], itself);
    named(&mut sums["before"], itself);
    named(&mut sums["sessions"], |_| true);
    for stage in sums["stages"].as_array_mut().into_iter().flatten() {
        named(&mut stage["agents"], itself);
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
