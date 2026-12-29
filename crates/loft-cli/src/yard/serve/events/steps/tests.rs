//! A task's steps from its agents' events: what begins each kind of step, what joins the step an
//! agent is in, and what a step names and counts.

use serde_json::{Value, json};

use super::{Asked, Steps, Told};
use crate::yard::session::event::Event;

const TASK: &str = "task-1";

/// The events of session `s1`, taken as they are told, and its Yard Log as the page reads it.
struct Session {
    steps: Steps,
    log: Value,
}

impl Session {
    fn new() -> Self {
        Self {
            steps: Steps::default(),
            log: json!({
                "stages": [{ "runs": [] }],
                "tokenSums": {
                    "sessions": [{ "host": "claude-code", "session": "s1" }],
                    "tasks": [{ "task": TASK }, { "task": "task-2" }],
                },
            }),
        }
    }

    /// Takes the event of `kind` at `second` of 10:00 with `more` fields, its agent's task active.
    fn at(&mut self, second: u32, kind: &str, more: &Value) -> &mut Self {
        self.on(Some(TASK), second, kind, more)
    }

    fn on(&mut self, task: Option<&str>, second: u32, kind: &str, more: &Value) -> &mut Self {
        let (minute, second) = (second / 60, second % 60);
        let mut posted = json!({
            "session": "s1", "dir": "/work", "kind": kind,
            "at": format!("2026-01-01T10:{minute:02}:{second:02}Z"),
        });
        for (name, value) in more.as_object().unwrap() {
            posted[name] = value.clone();
        }
        self.steps.take(&Event::read(&posted).unwrap(), task);
        self
    }

    /// A request at `second` that calls `tools`, of one token of each count.
    fn asks(&mut self, second: u32, tools: &[&str]) -> &mut Self {
        self.at(second, "request", &asking(tools))
    }

    /// The tool call `call` of `tool` from `second` until `end`, with `more` fields of its start.
    fn runs(&mut self, (second, end): (u32, u32), tool: &str, more: &Value) -> &mut Self {
        let mut start = json!({ "tool": tool, "call": format!("{tool}-{second}") });
        for (name, value) in more.as_object().unwrap() {
            start[name] = value.clone();
        }
        let call = json!({ "call": start["call"] });
        self.at(second, "tool.start", &start)
            .at(end, "tool.end", &call)
    }

    fn told(&self) -> Value {
        let asked = Asked::of(&self.log);
        let mut told = Told::default();
        told.add(&self.steps, ("claude-code", "s1"), &asked);
        told.json()
    }

    /// The task's only entry.
    fn task(&self) -> Value {
        let told = self.told();
        assert_eq!(told.as_array().map(Vec::len), Some(1), "{told}");
        told[0].clone()
    }

    /// Each step's kind with the number of its requests.
    fn kinds(&self) -> Vec<(String, u64)> {
        let task = self.task();
        let steps = task["steps"].as_array().unwrap().iter();
        let kinds = steps.map(|step| {
            let kind = step["kind"].as_str().unwrap().to_owned();
            (kind, step["requests"].as_u64().unwrap())
        });
        kinds.collect()
    }
}

fn asking(tools: &[&str]) -> Value {
    json!({
        "model": "opus", "tools": tools,
        "tokens": { "input": 1, "cacheRead": 1, "cacheWrite": 1, "output": 1 },
    })
}

fn steps(kinds: &[(&str, u64)]) -> Vec<(String, u64)> {
    let owned = kinds
        .iter()
        .map(|(kind, requests)| ((*kind).to_owned(), *requests));
    owned.collect()
}

#[test]
fn a_task_is_study_until_an_edit_begins_a_step_of_changes_and_a_check_a_step_of_checks() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .asks(2, &["Read"])
        .runs((2, 3), "Read", &json!({ "reads": ["source"] }))
        .asks(5, &["Edit"])
        .runs((5, 6), "Edit", &json!({ "edits": ["source"] }))
        .asks(8, &["Bash"])
        .runs((8, 20), "Bash", &json!({}))
        .at(8, "shell", &json!({ "programs": ["cd", "cargo"] }))
        .asks(22, &["Edit"])
        .runs((22, 23), "Edit", &json!({ "edits": ["source"] }));
    let kinds = steps(&[("study", 1), ("change", 1), ("check", 1), ("change", 1)]);
    assert_eq!(session.kinds(), kinds);
    let task = session.task();
    let work: Vec<&str> = (task["work"].as_array().unwrap().iter())
        .map(|sum| sum["kind"].as_str().unwrap())
        .collect();
    assert_eq!(work, ["study", "change", "check"], "{task}");
    assert_eq!(task["work"][1]["requests"], 2, "{task}");
    assert_eq!(task["work"][1]["total"], 8, "{task}");
}

/// A request told with no list of its tools.
fn unlisted() -> Value {
    let mut request = asking(&[]);
    request.as_object_mut().unwrap().remove("tools");
    request
}

#[test]
fn a_request_without_a_tool_list_starts_the_step_of_the_work_that_follows_it() {
    let mut session = Session::new();
    let request = unlisted();
    session
        .at(0, "turn.start", &json!({}))
        .at(2, "request", &request)
        .runs((2, 3), "Edit", &json!({ "edits": ["source"] }))
        .at(5, "request", &request)
        .runs((5, 6), "Bash", &json!({}))
        .at(5, "shell", &json!({ "programs": ["cargo"] }))
        .at(8, "request", &request);
    assert_eq!(session.kinds(), steps(&[("change", 1), ("check", 2)]));
}

#[test]
fn a_turn_that_begins_with_a_tool_gives_each_request_without_a_tool_list_the_work_before_it() {
    let mut session = Session::new();
    let request = unlisted();
    session
        .at(0, "turn.start", &json!({}))
        .runs((2, 3), "Read", &json!({}))
        .at(3, "request", &request)
        .runs((5, 6), "Edit", &json!({ "edits": ["source"] }))
        .at(6, "request", &request)
        .at(8, "shell", &json!({ "programs": ["cargo"] }))
        .at(9, "request", &request);
    let kinds = steps(&[("study", 1), ("change", 1), ("check", 1)]);
    assert_eq!(session.kinds(), kinds);
}

#[test]
fn a_turn_that_begins_with_a_request_gives_it_every_tool_until_the_next_is_told_of() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .at(1, "request", &unlisted())
        .runs((1, 2), "Read", &json!({}))
        // Which of the two asked for it nothing says.
        .at(
            4,
            "tool.start",
            &json!({ "tool": "Edit", "call": "e1", "edits": ["source"] }),
        )
        .at(5, "request", &unlisted());
    assert_eq!(session.kinds(), steps(&[("change", 2)]));
}

#[test]
fn work_no_request_was_given_in_its_turn_is_no_later_turn_s_unless_a_request_names_it() {
    let turns = |request: &Value| {
        let mut session = Session::new();
        session
            .at(0, "turn.start", &json!({}))
            .runs((2, 3), "Edit", &json!({ "edits": ["source"] }))
            .at(3, "shell", &json!({ "programs": ["cargo"] }))
            .at(4, "turn.end", &json!({}))
            .at(5, "turn.start", &json!({}))
            .at(6, "request", request);
        session.kinds()
    };
    for request in [unlisted(), asking(&[]), asking(&["Read"])] {
        assert_eq!(turns(&request), steps(&[("study", 1)]), "{request}");
    }
    assert_eq!(turns(&asking(&["Edit"])), steps(&[("change", 1)]));
    assert_eq!(turns(&asking(&["Bash"])), steps(&[("check", 1)]));
}

#[test]
fn a_tool_that_starts_a_turn_is_not_the_work_of_the_last_request_of_the_turn_before() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .at(1, "request", &unlisted())
        .at(2, "turn.end", &json!({}))
        .at(5, "turn.start", &json!({}))
        .runs((6, 7), "Edit", &json!({ "edits": ["source"] }))
        .at(8, "request", &unlisted());
    assert_eq!(session.kinds(), steps(&[("study", 1), ("change", 1)]));
}

#[test]
fn a_request_that_neither_edits_nor_checks_belongs_to_the_step_its_agent_is_in() {
    let mut session = Session::new();
    session
        .asks(1, &["Read"])
        .asks(2, &["Edit"])
        .runs((2, 3), "Edit", &json!({ "edits": ["source"] }))
        .asks(4, &["Read", "Bash"])
        .at(4, "shell", &json!({ "programs": ["git", "rg"] }))
        .asks(6, &[]);
    assert_eq!(session.kinds(), steps(&[("study", 1), ("change", 3)]));
}

#[test]
fn a_tool_told_before_the_request_that_asked_for_it_counts_toward_that_request() {
    let mut session = Session::new();
    session
        .asks(1, &["Read"])
        .runs((1, 2), "Read", &json!({}))
        .at(
            4,
            "tool.start",
            &json!({ "tool": "Edit", "call": "e1", "edits": ["source"] }),
        )
        .asks(4, &["Edit"])
        .at(5, "tool.end", &json!({ "call": "e1" }))
        .at(7, "shell", &json!({ "programs": ["./mvnw"] }))
        .asks(7, &["Bash"]);
    assert_eq!(
        session.kinds(),
        steps(&[("study", 1), ("change", 1), ("check", 1)])
    );
}

#[test]
fn loft_s_own_checks_and_a_declared_check_s_run_begin_a_step_of_checks() {
    let mut session = Session::new();
    session
        .asks(1, &["Bash"])
        .runs((1, 2), "Bash", &json!({ "loft": ["show"] }))
        .asks(3, &["Bash"])
        .runs((3, 4), "Bash", &json!({ "loft": ["check"] }));
    assert_eq!(session.kinds(), steps(&[("study", 1), ("check", 1)]));
    let mut session = Session::new();
    session
        .asks(1, &["Bash"])
        .runs((1, 2), "Bash", &json!({}))
        .asks(10, &["Bash"])
        .runs((10, 40), "Bash", &json!({}));
    assert_eq!(session.kinds(), steps(&[("study", 2)]));
    let run = |by: &Value, at: &str| json!({ "started": { "by": by, "at": at } });
    let main = json!({ "host": "claude-code", "session": "s1" });
    let sub = json!({ "host": "claude-code", "session": "s1", "agent": "a1", "agentType": "x" });
    session.log["stages"][0]["runs"] = json!([run(&sub, "2026-01-01T10:00:11Z")]);
    assert_eq!(
        session.kinds(),
        steps(&[("study", 2)]),
        "another agent's run"
    );
    session.log["stages"][0]["runs"] = json!([run(&main, "2026-01-01T10:00:11Z")]);
    assert_eq!(session.kinds(), steps(&[("study", 1), ("check", 1)]));
}

#[test]
fn agents_that_work_on_one_task_at_once_each_have_steps_of_their_own() {
    let sub = |more: &Value| {
        let mut event = more.clone();
        event["agent"] = json!({ "id": "a1", "type": "builder" });
        event
    };
    let mut session = Session::new();
    session
        .asks(1, &["Read"])
        .at(2, "subagent.start", &sub(&json!({})))
        .at(4, "request", &sub(&asking(&["Edit"])))
        .at(
            4,
            "tool.start",
            &sub(&json!({ "tool": "Edit", "call": "e1", "edits": ["source"] })),
        )
        .asks(5, &["Read"])
        .at(6, "request", &sub(&asking(&[])));
    assert_eq!(session.kinds(), steps(&[("study", 2), ("change", 2)]));
    let task = session.task();
    assert!(task["steps"][0].get("agent").is_none(), "{task}");
    assert_eq!(
        task["steps"][1]["agent"],
        json!({ "id": "a1", "type": "builder" })
    );
    assert_eq!(task["steps"][1]["started"], "2026-01-01T10:00:02Z");
}

#[test]
fn a_step_s_time_at_work_leaves_out_a_wait_for_the_person_and_the_time_between_turns() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .asks(10, &["Read"])
        .runs((10, 15), "Read", &json!({}))
        .asks(20, &["mcp__yard__yard_wait"])
        .runs((20, 80), "mcp__yard__yard_wait", &json!({}))
        .asks(85, &[])
        .at(85, "turn.end", &json!({}))
        .at(300, "turn.start", &json!({}))
        .asks(304, &[]);
    let task = session.task();
    // 0 to 15, 15 to 20, 80 to 85 and 300 to 304.
    assert_eq!(task["seconds"], 29, "{task}");
    assert_eq!(task["steps"][0]["started"], "2026-01-01T10:00:00Z");
    assert_eq!(task["steps"][0]["ended"], "2026-01-01T10:05:04Z");
}

#[test]
fn a_step_names_its_tools_with_their_calls_and_its_check_programs_and_nothing_else_of_a_command() {
    let mut session = Session::new();
    session.asks(1, &["Read", "Read", "Bash"]).at(
        1,
        "shell",
        &json!({ "programs": ["/opt/bin/cargo", "deploy-shelf"] }),
    );
    let step = &session.task()["steps"][0];
    let tools = json!([{ "tool": "Bash", "calls": 1 }, { "tool": "Read", "calls": 2 }]);
    assert_eq!(step["tools"], tools, "{step}");
    assert_eq!(step["programs"], json!(["cargo"]), "{step}");
    assert!(!step.to_string().contains("deploy-shelf"), "{step}");
    assert!(!step.to_string().contains("/opt"), "{step}");
}

#[test]
fn a_compaction_s_tokens_join_the_step_its_agent_is_in_as_no_request() {
    let mut session = Session::new();
    session.asks(1, &["Read"]).at(
        2,
        "compaction",
        &json!({ "model": "opus", "tokens": { "input": 5, "output": 5 } }),
    );
    let task = session.task();
    assert_eq!(task["requests"], 1, "{task}");
    assert_eq!(task["tokens"]["input"], 6, "{task}");
    assert_eq!(session.kinds(), steps(&[("study", 1)]));
}

/// A group of requests, of which its host says `group`, of ten tokens of each count.
fn grouping(group: &Value) -> Value {
    json!({
        "model": "fixture", "group": group,
        "tokens": { "input": 10, "cacheRead": 10, "cacheWrite": 10, "output": 10 },
    })
}

#[test]
fn a_group_of_requests_has_what_its_turn_did_from_its_start_and_only_the_calls_its_host_said() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .runs((10, 12), "Read", &json!({}))
        .at(20, "request", &grouping(&json!({ "calls": 2 })))
        .at(20, "turn.end", &json!({}))
        .at(100, "turn.start", &json!({}))
        .runs((110, 112), "Write", &json!({ "edits": ["source"] }))
        // Two models answered in the turn, which is one step all the same.
        .at(130, "request", &grouping(&json!({ "calls": 3 })))
        .at(130, "request", &grouping(&json!({ "calls": 1 })))
        .at(130, "turn.end", &json!({}));
    assert_eq!(session.kinds(), steps(&[("study", 2), ("change", 4)]));
    let task = session.task();
    assert_eq!(task["seconds"], 50, "{task}");
    assert_eq!(task["steps"][1]["started"], "2026-01-01T10:01:40Z");
    assert_eq!(task["steps"][1]["total"], 80, "{task}");
    assert!(task.get("requestsPartial").is_none(), "{task}");
    // One whose host said no number adds none, and says so of every sum it is in.
    session
        .at(200, "turn.start", &json!({}))
        .at(210, "request", &grouping(&json!({})))
        .at(210, "turn.end", &json!({}));
    let task = session.task();
    assert_eq!(task["requests"], 6, "{task}");
    for partial in [&task, &task["steps"][1], &task["work"][1]] {
        assert_eq!(partial["requestsPartial"], true, "{partial}");
    }
    assert!(task["steps"][0].get("requestsPartial").is_none(), "{task}");
}

#[test]
fn a_group_s_time_at_work_leaves_out_each_wait_for_the_person_and_none_twice() {
    let wait = "mcp__yard__yard_wait";
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .runs((10, 40), wait, &json!({}))
        .at(50, "tool.start", &json!({ "tool": wait, "call": "one" }))
        .at(55, "tool.start", &json!({ "tool": wait, "call": "two" }))
        .at(60, "tool.end", &json!({ "call": "one" }))
        .at(70, "tool.end", &json!({ "call": "two" }))
        // One that the turn's end cuts short.
        .at(80, "tool.start", &json!({ "tool": wait, "call": "three" }))
        .at(90, "request", &grouping(&json!({})))
        .at(90, "turn.end", &json!({}));
    assert_eq!(session.task()["seconds"], 30, "{}", session.task());
    session
        .at(200, "turn.start", &json!({}))
        .at(215, "request", &grouping(&json!({})));
    assert_eq!(session.task()["seconds"], 45, "{}", session.task());
    // One that is under way as a first group is told of counts for each group by its own share.
    session
        .at(300, "turn.start", &json!({}))
        .at(305, "tool.start", &json!({ "tool": wait, "call": "four" }))
        .at(315, "request", &grouping(&json!({})))
        .at(325, "tool.end", &json!({ "call": "four" }))
        .at(335, "request", &grouping(&json!({})));
    assert_eq!(session.task()["seconds"], 60, "{}", session.task());
}

#[test]
fn a_declared_check_s_run_anywhere_in_a_group_s_turn_makes_it_a_step_of_checks() {
    let main = json!({ "host": "claude-code", "session": "s1" });
    for (at, kind) in [
        ("10:00:30", "study"),
        ("10:01:10", "check"),
        ("10:01:50", "study"),
    ] {
        let mut session = Session::new();
        session
            .at(60, "turn.start", &json!({}))
            .runs((70, 75), "Shell", &json!({}))
            .at(100, "request", &grouping(&json!({ "calls": 2 })));
        let started = json!({ "by": main, "at": format!("2026-01-01T{at}Z") });
        session.log["stages"][0]["runs"] = json!([{ "started": started }]);
        assert_eq!(session.kinds(), steps(&[(kind, 2)]), "{at}");
    }
}

#[test]
fn a_request_made_for_no_task_is_in_no_step_and_its_tools_are_not_the_next_task_s() {
    let mut session = Session::new();
    session
        .on(None, 1, "request", &asking(&["Edit"]))
        .on(
            None,
            1,
            "tool.start",
            &json!({ "tool": "Edit", "call": "e1", "edits": ["source"] }),
        )
        .asks(5, &["Read"]);
    assert_eq!(session.kinds(), steps(&[("study", 1)]));
}

#[test]
fn a_malformed_group_never_asserts_a_single_call() {
    for group in [
        json!([]),
        json!(null),
        json!(2),
        json!("two"),
        json!({ "calls": -1 }),
        json!({ "calls": "2" }),
        json!({ "calls": 0 }),
    ] {
        let mut session = Session::new();
        session
            .at(0, "turn.start", &json!({}))
            .at(1, "request", &grouping(&group));
        let task = session.task();
        assert_eq!(task["requests"], 0, "{group} {task}");
        assert_eq!(task["requestsPartial"], true, "{group} {task}");
        assert_eq!(task["total"], 40, "{group} {task}");
    }
}

#[test]
fn a_wrapped_checker_starts_checks_without_exposing_its_arguments() {
    let mut session = Session::new();
    session
        .at(0, "turn.start", &json!({}))
        .asks(1, &["Bash"])
        .runs((1, 2), "Bash", &json!({"shellWork":"check"}))
        .at(1, "shell", &json!({"programs":["timeout"]}));
    assert_eq!(session.kinds(), steps(&[("check", 1)]));
}

mod overlaps;
