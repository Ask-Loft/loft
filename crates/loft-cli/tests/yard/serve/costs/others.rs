//! What the page server keeps of each agent beside its tokens: the provider and the host's
//! version, each model it ran on, which an Assembly's read names, and every other count its host
//! reports, each where the host reports it and absent where it does not.

use serde_json::json;

use super::{branch, request, served, totals};
use crate::common::served::log_of;
use crate::common::yard::events::{open, post, tokens};
use crate::yard::assembly::{assembly, started};

/// A request of subagent `a1`, an Explore agent on `haiku`, at second `second`, of two tokens of
/// each count.
fn explore(yard: &crate::common::yard::Yard, second: u32) -> serde_json::Value {
    request(
        yard,
        second,
        &json!({ "model": "haiku", "agent": { "id": "a1", "type": "Explore" },
                 "tokens": tokens(2, 2, 2, 2) }),
    )
}

#[test]
fn the_provider_and_the_host_s_version_are_kept_as_reported_and_the_provider_unknown_where_none_is()
{
    let (yard, served) = open();
    let reported = json!({ "provider": "anthropic", "hostVersion": "2.1.0" });
    post(&served, &[request(&yard, 1, &reported), explore(&yard, 2)]);
    let text = totals(&yard);
    assert!(
        text.contains("host: claude-code\nhostVersion: 2.1.0\n"),
        "{text}"
    );
    assert!(
        text.contains("  - agent: main\n    model: opus\n    provider: anthropic\n"),
        "{text}"
    );
    assert!(
        text.contains("    type: Explore\n    model: haiku\n    input: 2\n"),
        "a provider the host did not report is not written {text}"
    );
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    let providers: Vec<_> = sums["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|agent| (agent["model"].clone(), agent["provider"].clone()))
        .collect();
    assert_eq!(
        providers,
        [
            (json!("opus"), json!("anthropic")),
            (json!("haiku"), json!("unknown"))
        ],
        "{sums}"
    );
    assert_eq!(sums["sessions"][0]["hostVersion"], "2.1.0", "{sums}");
}

#[test]
fn an_assembly_s_read_names_every_model_its_agents_ran_on() {
    let yard = started();
    let served = served(&yard);
    post(
        &served,
        &[
            request(&yard, 1, &json!({})),
            explore(&yard, 2),
            request(&yard, 3, &json!({})),
        ],
    );
    assert_eq!(assembly(&yard)["models"], json!(["haiku", "opus"]));
}

#[test]
fn a_subagent_on_another_model_is_counted_once_under_its_own_model_and_never_as_its_main_agent_s() {
    let yard = started();
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({})), explore(&yard, 2)]);
    let text = totals(&yard);
    let agents = "agents:
  - agent: main
    model: opus
    input: 1
    cacheRead: 1
    cacheWrite: 1
    output: 1
  - agent: a1
    type: Explore
    model: haiku
    input: 2
";
    assert!(text.contains(agents), "{text}");
    assert!(text.contains("tokens:\n  input: 3\n"), "{text}");
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    assert_eq!(sums["agents"][1]["who"], "Explore", "{sums}");
    assert_eq!(sums["agents"][1]["model"], "haiku", "{sums}");
    assert_eq!(sums["agents"][0]["tokens"]["input"], 1, "{sums}");
}

#[test]
fn cache_writes_by_lifetime_web_searches_and_fetches_and_thinking_are_kept_as_counts_of_their_own()
{
    let (yard, served) = open();
    let others = json!({ "cacheWrite5m": 3, "cacheWrite1h": 2, "webSearches": 1,
                         "webFetches": 4, "thinking": 7 });
    let reported = json!({ "tokens": tokens(1, 1, 5, 10), "others": others });
    post(&served, &[request(&yard, 1, &reported)]);
    let text = totals(&yard);
    let kept = "others:
  cacheWrite5m: 3
  cacheWrite1h: 2
  webSearches: 1
  webFetches: 4
  thinking: 7
";
    assert!(text.contains(kept), "{text}");
    assert!(
        text.contains("tokens:\n  input: 1\n  cacheRead: 1\n  cacheWrite: 5\n  output: 10\n"),
        "the thinking tokens stay in the output count as the host gave it {text}"
    );
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    assert_eq!(sums["others"], others, "{sums}");
    assert_eq!(sums["agents"][0]["others"], others, "{sums}");
}

#[test]
fn tool_calls_are_counted_by_the_tool_s_name() {
    let (yard, served) = open();
    let called = json!({ "tools": ["Bash", "Read", "Bash"] });
    post(
        &served,
        &[
            request(&yard, 1, &called),
            request(&yard, 2, &json!({ "tools": ["mcp__loft__yard_read"] })),
        ],
    );
    let text = totals(&yard);
    let tools = "others:
  tools:
    - tool: Bash
      calls: 2
    - tool: Read
      calls: 1
    - tool: mcp__loft__yard_read
      calls: 1
";
    assert!(text.contains(tools), "{text}");
}

#[test]
fn a_count_the_host_does_not_report_is_absent_and_never_zero() {
    let (yard, served) = open();
    post(&served, &[request(&yard, 1, &json!({}))]);
    let text = totals(&yard);
    assert!(!text.contains("others:"), "{text}");
    post(
        &served,
        &[request(
            &yard,
            2,
            &json!({ "others": { "webSearches": 1 } }),
        )],
    );
    let text = totals(&yard);
    assert!(text.contains("others:\n  webSearches: 1\n"), "{text}");
    for absent in [
        "cacheWrite5m",
        "cacheWrite1h",
        "webFetches",
        "thinking",
        "tools",
    ] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    assert_eq!(sums["others"], json!({ "webSearches": 1 }), "{sums}");
}
