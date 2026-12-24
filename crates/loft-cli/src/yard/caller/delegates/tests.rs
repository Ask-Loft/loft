//! Launches kept and sessions linked to them, over the prompts T3 Code sent real children in
//! December 2026 in each of the three hosts, with other words for the task.

use serde_json::{Value, json};
use yardlog::{Agent, Time};
use yardlog_store::home::{Home, HomeFile};

use super::{KEPT, Launch, Takes, WAITS, forget, keep, launches, link};

const TASK: &str = "Read the parser and say what it does.\n\nChange nothing. Answer in two lines.";
const SENDER: &str =
    "[T3 Code: the agent in T3 thread \"7c1b\" sent this message, not the user.]\n\n";
const ROLE: &str = "Act as the review sub-agent for this task.\n\n";

struct Machine(Home);

impl Machine {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("loft-delegates-{}", uuid::Uuid::new_v4()));
        Self(Home::at(dir))
    }

    fn held(&self) -> Value {
        let held = self.0.read(HomeFile::Delegates).unwrap();
        held.map_or(Value::Null, |held| serde_json::from_slice(&held).unwrap())
    }

    fn launch(&self, agent: &Agent, call: &str, seconds: u64) {
        self.launch_with(
            agent,
            call,
            &json!({"task": TASK, "role": "review"}),
            seconds,
        );
    }

    fn launch_with(&self, agent: &Agent, call: &str, input: &Value, seconds: u64) {
        let launch = Launch::read(Some("mcp__t3-code__delegate_task"), input).unwrap();
        assert!(keep(&self.0, (agent, "/w", Some(call)), launch, at(seconds)).is_ok());
    }

    /// Whether the served session of `agent` is linked by its first `prompt`.
    fn links(&self, agent: &Agent, prompt: &str, seconds: u64) -> bool {
        self.link(agent, (prompt, seconds), (true, false))
    }

    fn link(&self, agent: &Agent, (prompt, seconds): (&str, u64), how: (bool, bool)) -> bool {
        let takes = if how.0 { Takes::Any } else { Takes::Launch };
        self.takes(agent, (prompt, seconds), (takes, how.1))
    }

    fn takes(
        &self,
        agent: &Agent,
        (prompt, seconds): (&str, u64),
        (takes, prompted): (Takes, bool),
    ) -> bool {
        let how = (takes, || prompted);
        link(&self.0, agent, (prompt, at(seconds)), how).unwrap_or_else(|_| panic!("no link"))
    }

    fn launcher(&self, agent: &Agent) -> Option<Agent> {
        self.launched_from(agent).map(|(launcher, _)| launcher)
    }

    fn launched_from(&self, agent: &Agent) -> Option<(Agent, String)> {
        let known = crate::yard::caller::Continuations::read(Some(&self.0))
            .ok()
            .unwrap();
        let nearest = known.launchers(agent).first().copied();
        nearest.map(|(launcher, dir)| (launcher.clone(), dir.to_owned()))
    }

    /// What is linked of the Claude Code session `session`.
    fn linked(&self, session: &str) -> Value {
        self.held()["links"][session].clone()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.dir());
    }
}

fn at(seconds: u64) -> Time {
    Time::from_unix_seconds(1_792_670_400 + seconds).unwrap()
}

fn codex() -> Agent {
    Agent::main_in("codex", "parent")
}

fn child(session: &str) -> Agent {
    Agent::main(session)
}

/// What T3 Code gives a child of Grok Build.
fn in_tags(request: &str) -> String {
    format!(
        "<timestamp>Wed</timestamp>\n<user_query>\n<t3_code_orchestration_instructions>\nUse \
         tools.\n</t3_code_orchestration_instructions>\n\n<user_request>\n{request}\n\
         </user_request>\n\n<runtime_info>x</runtime_info>\n</user_query>"
    )
}

#[test]
fn the_tool_is_known_by_the_last_part_of_its_name_whatever_its_server_is_called() {
    for name in [
        "delegate_task",
        "mcp__t3-code__delegate_task",
        "mcp__t3_code_direct__delegate_task",
        "MCP:delegate_task",
        "t3-code/delegate_task",
        "t3-code.delegate_task",
        "mcp__t3.code__delegate_task",
    ] {
        assert!(launches(name), "{name}");
    }
    for name in [
        "undelegate_task",
        "spawn_delegate_task",
        "mcp__agents__spawn_delegate_task",
        "MCP:pre-delegate_task",
        "MCP:spawn__delegate_task",
        "agents/spawn__delegate_task",
        "_delegate_task",
        "delegate_task_status",
        "task",
        "mcp__t3-code__task_status",
    ] {
        assert!(!launches(name), "{name}");
    }
}

#[test]
fn a_launch_is_read_of_an_input_given_as_an_object_as_its_text_or_with_its_arguments_within() {
    let plain = json!({"task": format!("\n{TASK} "), "role": "review", "mode": "wait"});
    let launch = Launch::read(Some("MCP:delegate_task"), &plain).unwrap();
    assert_eq!(launch.task, TASK);
    assert_eq!(launch.role.as_deref(), Some("review"));
    let within = json!({"toolName": "delegate_task", "arguments": plain});
    for input in [json!(plain.to_string()), json!(within.to_string()), within] {
        assert_eq!(
            Launch::read(Some("delegate_task"), &input),
            Some(launch.clone())
        );
    }
    for input in [
        json!({"task": " "}),
        json!("task"),
        json!("\"x\""),
        Value::Null,
        json!({}),
    ] {
        assert_eq!(Launch::read(Some("delegate_task"), &input), None, "{input}");
    }
    assert_eq!(Launch::read(Some("Bash"), &plain), None);
    assert_eq!(Launch::read(None, &plain), None);
}

#[test]
fn a_role_of_main_is_kept_as_none_from_a_call_and_from_a_role_line() {
    let machine = Machine::new();
    for (role, kept) in [("main", Value::Null), ("maintainer", json!("maintainer"))] {
        let input = json!({"task": format!("Work as {role}."), "role": role});
        machine.launch_with(&codex(), role, &input, 0);
        let held = machine.held();
        let mut launches = held["launches"].as_array().unwrap().iter();
        let launch = launches.find(|launch| launch["call"] == role).unwrap();
        assert_eq!(launch["role"], kept, "{role}");
        // No launch holds the task of this one, whose launcher is then not known.
        let prompt = format!("{SENDER}Act as the {role} sub-agent for this task.\n\n{TASK}");
        assert!(machine.links(&child(role), &prompt, 5));
        let linked = machine.linked(role);
        assert_eq!(linked["launcher"], "unknown");
        assert_eq!(linked["role"], kept, "{role}");
    }
}

#[test]
fn a_role_line_that_names_no_role_gives_none() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}Act as the  sub-agent for this task.\n\n{TASK}");
    assert!(machine.links(&child("c1"), &prompt, 5));
    assert_eq!(machine.linked("c1")["launcher"], "unknown");
    assert_eq!(machine.linked("c1")["role"], Value::Null);
}

#[test]
fn a_launch_names_its_launcher_directory_and_role_and_holds_none_of_the_task_s_words() {
    let machine = Machine::new();
    let sub = Agent::sub("s1", "a1", "worker");
    machine.launch(&sub, "call-1", 0);
    let held = machine.held();
    let launch = &held["launches"][0];
    assert_eq!(
        launch["launcher"],
        json!({"host": "claude-code", "session": "s1", "agent": "a1", "agentType": "worker"})
    );
    assert_eq!(
        (&launch["dir"], &launch["role"]),
        (&json!("/w"), &json!("review"))
    );
    assert_eq!(launch["length"], json!(TASK.len()));
    assert_eq!(launch["digest"].as_str().unwrap().len(), 64);
    let text = held.to_string();
    for word in ["parser", "Change", "Answer"] {
        assert!(!text.contains(word), "{text}");
    }
}

#[test]
fn a_child_s_first_prompt_links_it_to_its_launcher_whatever_t3_code_writes_around_the_task() {
    let bare = format!("{SENDER}{TASK}");
    let role = format!("{SENDER}{ROLE}{TASK}");
    let linked = "[T3 Code: the agent in T3 thread \"7c1b\" on linked environment \"vps\" sent \
                  this message, not the user.]\n\n";
    for prompt in [
        bare.clone(),
        format!("{role}\n"),
        in_tags(&bare),
        in_tags(&role),
        format!("{linked}{TASK}"),
    ] {
        let machine = Machine::new();
        machine.launch(&codex(), "call-1", 0);
        assert!(machine.links(&child("c1"), &prompt, 5), "{prompt}");
        let (launcher, dir) = machine.launched_from(&child("c1")).unwrap();
        assert_eq!((launcher, dir.as_str()), (codex(), "/w"));
        assert_eq!(machine.linked("c1")["role"], "review");
    }
}

#[test]
fn a_prompt_that_holds_more_or_less_than_the_task_is_not_that_launch_s() {
    for text in [
        format!("{SENDER}{TASK} And more."),
        format!("{SENDER}{}", &TASK[..TASK.len() - 1]),
        format!("{SENDER}First: {TASK}"),
        in_tags(&format!("{SENDER}{TASK}\n<other>")),
    ] {
        let machine = Machine::new();
        machine.launch(&codex(), "call-1", 0);
        assert!(machine.links(&child("c1"), &text, 5), "{text}");
        assert_eq!(machine.linked("c1")["launcher"], "unknown", "{text}");
        assert_eq!(machine.held()["launches"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn a_task_that_opens_with_the_words_of_a_role_line_is_matched_whole() {
    let machine = Machine::new();
    let task = format!("{ROLE}{TASK}");
    machine.launch_with(&codex(), "call-1", &json!({"task": task}), 0);
    assert!(machine.links(&child("c1"), &format!("{SENDER}{task}"), 5));
    assert_eq!(machine.launcher(&child("c1")), Some(codex()));
}

#[test]
fn of_two_launches_with_one_task_the_earlier_links_first_and_each_links_once() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    machine.launch(&codex(), "call-1", 0);
    machine.launch(&Agent::main("s2"), "call-1", 0);
    assert!(machine.links(&child("c1"), &prompt, 5));
    assert!(machine.links(&child("c2"), &prompt, 5));
    assert_eq!(machine.launcher(&child("c1")), Some(codex()));
    assert_eq!(machine.launcher(&child("c2")), Some(Agent::main("s2")));
    // No launch is left for a third.
    assert!(machine.links(&child("c3"), &prompt, 6));
    assert_eq!(machine.linked("c3")["launcher"], "unknown");
}

#[test]
fn a_call_a_host_tells_of_twice_is_one_launch() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    machine.launch(&codex(), "call-1", 1);
    assert_eq!(machine.held()["launches"].as_array().unwrap().len(), 1);
}

#[test]
fn a_prompt_with_no_sender_line_links_only_by_a_task_that_opens_with_a_command() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    assert!(!machine.links(&child("c1"), TASK, 5));
    for (at, task) in ["/review the parser", "$loft:yard keep it"]
        .into_iter()
        .enumerate()
    {
        let session = format!("command-{at}");
        // The person may type it too: nothing is known of it unless a launch holds it.
        assert!(!machine.links(&child(&session), task, 5));
        machine.launch_with(&codex(), task, &json!({"task": task}), 0);
        assert!(machine.links(&child(&session), task, 5), "{task}");
        assert_eq!(machine.launcher(&child(&session)), Some(codex()));
    }
    machine.launch_with(&codex(), "call-3", &json!({"task": "$20 is the price"}), 0);
    assert!(!machine.links(&child("c4"), "$20 is the price", 5));
}

#[test]
fn a_sender_line_with_a_task_no_launch_holds_leaves_the_launcher_unknown_where_yard_serves() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    // A session in which Yard Client waits, or whose tree uses no Loft, is written of nowhere.
    assert!(!machine.link(&child("c1"), (&prompt, 5), (false, false)));
    assert_eq!(machine.held(), Value::Null);
    assert!(machine.links(&child("c1"), &prompt, 5));
    assert!(machine.links(&child("c2"), &format!("{SENDER}{ROLE}{TASK}"), 5));
    assert_eq!(machine.linked("c1")["launcher"], "unknown");
    assert_eq!(machine.linked("c1").get("role"), None);
    assert_eq!(machine.linked("c2")["role"], "review");
    assert!(machine.launcher(&child("c1")).is_none());
}

#[test]
fn a_waiting_session_is_linked_where_a_launch_holds_its_task() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    assert!(machine.link(
        &child("c1"),
        (&format!("{SENDER}{TASK}"), 5),
        (false, false)
    ));
    assert!(machine.launcher(&child("c1")).is_some());
}

#[test]
fn a_later_prompt_links_nothing_and_leaves_a_link_as_it_is() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    machine.launch(&codex(), "call-1", 0);
    assert!(!machine.link(&child("c1"), (&prompt, 5), (true, true)));
    let log = |session: &str, kinds: &[&str]| {
        for kind in kinds {
            let line = json!({"kind": kind}).to_string();
            machine.0.append_event(session, line.as_bytes()).unwrap();
        }
    };
    log("c2", &["turn.start", "turn.end"]);
    assert!(!machine.links(&child("c2"), &prompt, 5));
    log("c3", &["turn.start", "request", "turn.start"]);
    assert!(!machine.links(&child("c3"), &prompt, 5));
    // The host may have told of the turn that starts now already.
    log("c4", &["turn.start"]);
    assert!(machine.links(&child("c4"), &prompt, 5));
    // So may a second hook of the same prompt, which spends no other launch.
    machine.launch(&Agent::main("s2"), "call-2", 6);
    assert!(machine.links(&child("c4"), &prompt, 7));
    assert_eq!(machine.held()["launches"].as_array().unwrap().len(), 1);
    log("c4", &["turn.end"]);
    assert!(!machine.links(&child("c4"), &prompt, 8));
    assert_eq!(machine.launcher(&child("c4")), Some(codex()));
}

#[test]
fn a_session_that_continues_a_delegate_s_has_its_launcher_and_its_prompt_links_nothing() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    machine.launch(&codex(), "call-1", 0);
    assert!(machine.links(&child("c1"), &prompt, 5));
    let continued = br#"{"c2": "c1"}"#;
    machine.0.write(HomeFile::Continuations, continued).unwrap();
    assert!(!machine.links(&child("c2"), &prompt, 6));
    assert_eq!(machine.launcher(&child("c2")), Some(codex()));
}

#[test]
fn a_launch_whose_call_failed_links_nothing() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    let call = ("mcp__t3-code__delegate_task", "call-1");
    // Another session may have a call of the same id.
    assert!(forget(&machine.0, &Agent::main("s2"), call).is_ok());
    assert_eq!(machine.held()["launches"].as_array().unwrap().len(), 1);
    assert!(forget(&machine.0, &codex(), call).is_ok());
    assert!(machine.links(&child("c1"), &format!("{SENDER}{TASK}"), 5));
    assert_eq!(machine.launcher(&child("c1")), None);
}

#[test]
fn a_launch_waits_24_hours_for_its_session_and_a_link_is_kept_90_days() {
    let prompt = format!("{SENDER}{TASK}");
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    assert!(machine.links(&child("c1"), &prompt, WAITS));
    assert_eq!(machine.launcher(&child("c1")), Some(codex()));
    machine.launch(&codex(), "call-2", 0);
    assert!(machine.links(&child("c2"), &prompt, WAITS + 1));
    assert_eq!(machine.launcher(&child("c2")), None);
    // The next launch drops one that waited too long, and the next link one kept too long.
    machine.launch(&codex(), "call-3", WAITS + 1);
    assert_eq!(machine.held()["launches"].as_array().unwrap().len(), 1);
    assert!(machine.links(&child("c3"), &prompt, WAITS + KEPT + 1));
    assert_eq!(machine.linked("c1"), Value::Null);
    assert_ne!(machine.linked("c2"), Value::Null);
}

#[test]
fn a_tag_that_nothing_opened_does_not_end_the_task() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    let longer = format!("{SENDER}{TASK}</user_request> and review the tests");
    assert!(machine.links(&child("c1"), &longer, 5));
    assert_eq!(machine.launcher(&child("c1")), None);
}

#[test]
fn a_closing_tag_within_a_task_does_not_end_the_task_that_t3_code_holds_in_that_tag() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    let longer = format!("{TASK}</user_request> and review the tests");
    machine.launch_with(&Agent::main("s2"), "call-2", &json!({"task": longer}), 1);
    assert!(machine.links(&child("c1"), &in_tags(&format!("{SENDER}{longer}")), 5));
    assert_eq!(machine.launcher(&child("c1")), Some(Agent::main("s2")));
}

#[test]
fn a_call_told_of_again_once_its_child_is_linked_is_no_second_launch() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    machine.launch(&codex(), "call-1", 0);
    assert!(machine.links(&child("c1"), &prompt, 5));
    machine.launch(&codex(), "call-1", 6);
    assert!(machine.links(&child("c2"), &prompt, 7));
    assert_eq!(machine.launcher(&child("c2")), None);
}

#[test]
fn a_session_whose_directory_uses_no_loft_is_linked_only_to_a_launch_made_near_it() {
    let machine = Machine::new();
    let prompt = format!("{SENDER}{TASK}");
    machine.launch(&codex(), "call-1", 0);
    let before = machine.held();
    let hears = |dir: &str| {
        let near = |from: &std::path::Path| from == std::path::Path::new(dir);
        machine.takes(
            &child("c1"),
            (&prompt, 5),
            (Takes::LaunchFrom(&near), false),
        )
    };
    assert!(!hears("/other"));
    assert_eq!(machine.held(), before);
    assert!(hears("/w"));
    assert_eq!(machine.launcher(&child("c1")), Some(codex()));
}

#[test]
fn a_launch_is_let_go_where_another_process_keeps_the_machine_s_files_locked() {
    let machine = Machine::new();
    machine.launch(&codex(), "call-1", 0);
    let before = machine.held();
    let locked = loft_ports::lock::lock(&machine.0.dir().join("lock")).unwrap();
    let input = json!({"task": "Another."});
    let launch = Launch::read(Some("delegate_task"), &input).unwrap();
    assert!(keep(&machine.0, (&codex(), "/w", Some("call-2")), launch, at(1)).is_err());
    drop(locked);
    assert_eq!(machine.held(), before);
}

#[test]
fn where_a_launch_was_made_is_asked_once_and_only_of_one_that_holds_the_task() {
    let machine = Machine::new();
    for call in 0..50 {
        let input = json!({"task": format!("Other {call}.")});
        machine.launch_with(&codex(), &call.to_string(), &input, 0);
    }
    for call in ["call-1", "call-2"] {
        machine.launch(&codex(), call, 0);
    }
    let asked = std::cell::Cell::new(0);
    let prompt = format!("{SENDER}{TASK}");
    for (session, there) in [("c1", false), ("c2", true)] {
        asked.set(0);
        let near = |_: &std::path::Path| {
            asked.set(asked.get() + 1);
            there
        };
        let how = (Takes::LaunchFrom(&near), false);
        assert_eq!(machine.takes(&child(session), (&prompt, 5), how), there);
        assert_eq!(asked.get(), 1, "both launches were made in one directory");
    }
}
