//! The steps of an Assembly's tasks as the page reads them: worked out by the page server from the
//! event logs of its machine, adding up to each task's counts, the same from a page server that
//! rebuilds the session; and the spec nodes its tasks name, with those around them.

use std::fs;

use serde_json::{Value, json};

use super::{branch, key_of, request, served};
use crate::common::served::log_of;
use crate::common::yard::Yard;
use crate::common::yard::events::{event, post, started as called};
use crate::yard::assembly::{started, started_with};

/// The Requirement of the Reading List labeled RQ-2.
const RQ_2: &str = "00000000-0000-4000-8000-00000000002b";

/// The task `t1` at Intent, active, serving `serves`.
fn task(serves: &[&str]) -> String {
    json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "active",
            "serves": serves}])
    .to_string()
}

/// A page server over an Assembly whose agent read, edited and tested for the task `t1`.
fn worked() -> (Yard, crate::common::served::Served) {
    let yard = started();
    yard.write("s1", &task(&[]), &[]);
    let served = served(&yard);
    let edit = json!({ "tool": "Edit", "edits": ["source"] });
    let posted = post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            request(&yard, 4, &json!({ "tools": ["Read"] })),
            called(&yard, "c1", 4, &json!({})),
            event(&yard, "tool.end", 5, &json!({ "call": "c1" })),
            request(&yard, 8, &json!({ "tools": ["Edit"] })),
            called(&yard, "c2", 8, &edit),
            event(&yard, "tool.end", 9, &json!({ "call": "c2" })),
            request(&yard, 12, &json!({ "tools": ["Bash"] })),
            called(&yard, "c3", 12, &json!({ "tool": "Bash" })),
            event(&yard, "shell", 12, &json!({ "programs": ["cargo"] })),
            event(&yard, "tool.end", 40, &json!({ "call": "c3" })),
        ],
    );
    assert_eq!(posted["recorded"], 11, "{posted}");
    (yard, served)
}

#[test]
fn a_task_s_steps_reach_the_page_in_order_and_add_up_to_the_task_s_counts() {
    let (yard, served) = worked();
    let log = log_of(&yard, &served, &branch(&yard));
    let told = &log["taskSteps"];
    assert_eq!(told.as_array().map(Vec::len), Some(1), "{told}");
    let of_task = &told[0];
    assert_eq!(of_task["task"], json!(key_of(&yard, "t1")), "{told}");
    let steps = of_task["steps"].as_array().unwrap();
    let seen: Vec<(&str, u64)> = (steps.iter())
        .map(|step| {
            (
                step["kind"].as_str().unwrap(),
                step["seconds"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [("study", 5), ("change", 4), ("check", 31)],
        "{of_task}"
    );
    assert_eq!(steps[2]["programs"], json!(["cargo"]), "{of_task}");
    let counted = &log["tokenSums"]["tasks"][0]["tokens"];
    assert_eq!(&of_task["tokens"], counted, "{of_task}");
    for count in ["input", "cacheRead", "cacheWrite", "output"] {
        let of_steps: u64 = (steps.iter())
            .map(|step| step["tokens"][count].as_u64().unwrap())
            .sum();
        assert_eq!(Some(of_steps), counted[count].as_u64(), "{count} {of_task}");
    }
}

#[test]
fn a_page_server_that_rebuilds_a_session_from_its_event_log_gives_the_same_steps() {
    let (yard, first) = worked();
    let branch = branch(&yard);
    let before = log_of(&yard, &first, &branch)["taskSteps"].clone();
    drop(first);
    let second = served(&yard);
    assert_eq!(log_of(&yard, &second, &branch)["taskSteps"], before);
}

#[test]
fn a_task_whose_session_s_event_log_is_not_on_the_machine_has_counts_and_no_steps() {
    let (yard, first) = worked();
    drop(first);
    fs::remove_file(yard.scratch.home().join(".yard/events/s1.jsonl")).unwrap();
    let second = served(&yard);
    let log = log_of(&yard, &second, &branch(&yard));
    assert_eq!(log["taskSteps"], json!([]), "{log}");
    assert_eq!(
        log["tokenSums"]["tasks"][0]["tokens"]["input"], 3,
        "{}",
        log["tokenSums"]
    );
}

#[test]
fn the_page_reads_the_nodes_a_task_serves_with_those_above_them_and_a_requirement_s_criteria() {
    let yard = started_with(Yard::with_spec());
    let written = yard.write("s1", &task(&[RQ_2]), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let served = served(&yard);
    let log = log_of(&yard, &served, &branch(&yard));
    let nodes = log["yardLog"]["assembly"]["nodes"].as_array().unwrap();
    let of_kind = |kind: &str| -> Vec<&Value> {
        let of_it = nodes.iter().filter(|node| node["kind"] == kind);
        of_it.collect()
    };
    let requirements = of_kind("requirement");
    assert_eq!(
        requirements.len(),
        1,
        "only the Requirement named {nodes:?}"
    );
    assert_eq!(requirements[0]["key"], RQ_2);
    assert_eq!(requirements[0]["label"], "RQ-2");
    let feature = &of_kind("feature")[0];
    assert_eq!(requirements[0]["parent"], feature["key"], "{nodes:?}");
    let criteria = of_kind("criterion");
    assert!(!criteria.is_empty(), "{nodes:?}");
    assert!(
        criteria.iter().all(|node| node["parent"] == RQ_2),
        "{nodes:?}"
    );
}

/// Three shell requests. The second runs a script and a check together, and
/// its edit may be learned after the third request has already run.
fn shell_calls(yard: &Yard, class: Option<&str>) -> Vec<Value> {
    let mut events = vec![event(yard, "turn.start", 0, &json!({}))];
    for (second, program) in [(1, "cat"), (4, "cargo"), (8, "cargo")] {
        let id = format!("shell-{second}");
        let mut start = json!({"tool":"Bash"});
        if second == 4
            && let Some(class) = class
        {
            start["shellWork"] = json!(class);
        }
        events.extend([
            request(yard, second, &json!({"tools":["Bash"]})),
            called(yard, &id, second, &start),
            event(yard, "shell", second, &json!({"programs":[program]})),
            event(
                yard,
                "tool.end",
                second + 1,
                &json!({"tool":"Bash","call":id}),
            ),
        ]);
    }
    events
}

#[test]
fn a_batched_shell_edit_credits_its_original_request_and_survives_replay() {
    use crate::common::{eventually, yard::events::log};
    use std::time::{Duration, UNIX_EPOCH};

    let mut yard = started();
    yard.write("s1", &task(&[]), &[]);
    let branch = branch(&yard);
    let name = "PRIVATE-file";
    yard.git = yard.git.clone().with(" M", name);
    let file = fs::File::create(yard.scratch.0.join(name)).unwrap();
    let at = "2026-01-01T10:00:05Z".parse::<yardlog::Time>().unwrap();
    file.set_modified(UNIX_EPOCH + Duration::new(at.unix_seconds(), 999_000_000))
        .unwrap();
    let first = served(&yard);
    let mut batch = shell_calls(&yard, Some("compare"));
    batch[5]["tools"] = json!(["Bash", "Bash"]);
    batch.splice(
        9..9,
        [
            called(
                &yard,
                "checker",
                5,
                &json!({"tool":"Bash","shellWork":"check"}),
            ),
            event(
                &yard,
                "tool.end",
                6,
                &json!({"tool":"Bash","call":"checker"}),
            ),
        ],
    );
    post(&first, &batch);
    assert!(eventually(|| log(&yard, "s1")
        .iter()
        .any(|e| e["kind"] == "shell.edit")));
    let events = log(&yard, "s1");
    assert!(!format!("{events:?}").contains("PRIVATE"));
    assert_eq!(events.last().unwrap()["call"], "shell-4");
    assert_eq!(
        events.last().unwrap()["beside"],
        json!([["checker", at.unix_seconds()]])
    );
    let before = log_of(&yard, &first, &branch)["taskSteps"].clone();
    let steps = &before[0]["steps"];
    assert_eq!(steps[0]["kind"], "study", "{before}");
    assert_eq!(steps[1]["kind"], "change", "{before}");
    assert_eq!(steps[2]["kind"], "check", "{before}");
    assert_eq!(before[0]["tokens"]["input"], 3);
    drop(first);
    file.set_modified(UNIX_EPOCH + Duration::from_secs(100_000_000))
        .unwrap();
    let second = served(&yard);
    assert_eq!(log_of(&yard, &second, &branch)["taskSteps"], before);
    assert_eq!(log(&yard, "s1"), events);
}

#[test]
fn shell_calls_in_old_logs_keep_their_original_steps() {
    let yard = started();
    yard.write("s1", &task(&[]), &[]);
    let first = served(&yard);
    post(&first, &shell_calls(&yard, None));
    let before = log_of(&yard, &first, &branch(&yard));
    let steps = before["taskSteps"][0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["kind"], "study");
    assert_eq!(steps[0]["tokens"]["input"], 1);
    assert_eq!(steps[1]["kind"], "check");
    assert_eq!(steps[1]["tokens"]["input"], 2);
}

#[test]
fn an_adapter_cannot_post_the_page_servers_edit_verdict() {
    let yard = started();
    yard.write("s1", &task(&[]), &[]);
    let first = served(&yard);
    let mut batch = shell_calls(&yard, Some("busy"));
    batch.push(event(&yard, "shell.edit", 4, &json!({"call":"shell-4"})));
    let result = post(&first, &batch);
    assert_eq!(result["rejected"].as_array().unwrap().len(), 1);
    let log = log_of(&yard, &first, &branch(&yard));
    assert_eq!(log["taskSteps"][0]["steps"][1]["kind"], "check");
}
