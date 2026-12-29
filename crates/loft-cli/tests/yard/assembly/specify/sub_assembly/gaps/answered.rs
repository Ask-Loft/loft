//! A gap the person answers: sent back to Specify, the main goes back there with the gap as the
//! return's reason, which names every gap answered so with it, pauses its sub-assemblies at work and
//! tells the main's last session; set aside, or answered in the person's words alone, the gap
//! closes and nothing moves or pauses. While a gap is open, the brief of each station of the main
//! gives it; once answered, only as the reason of the return it started.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::main_returns::{SHARER, ada, assembly_of, in_main, split};
use super::super::shipping::{AGENT, in_tree};
use super::{ADDED, ADDED_NAME, PROMPT, SEND_BACK, SET_ASIDE, SUB, gap, main_block, raised};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::SERVED;

/// The person's own words beside their answer.
const WORDS: &str = "Order them by title.";

/// What the agent of Share it found that its part does not say.
const SHARED: &str = "No criterion says who sees a shared shelf once its link is revoked.";

/// The person's `answers` given in the terminal of the main's agent, with git answering from
/// `git`: the answer's result.
fn answer(yard: &Yard, git: &GitScenario, answers: &Value) -> Value {
    let input = yard.scratch.home().join("answers.json");
    fs::write(&input, answers.to_string()).unwrap();
    let input = input.display().to_string();
    let (code, answered) = in_main(yard, git, ("answer", &["answer", "--input", &input]));
    assert_eq!(code, Some(0), "{answered}");
    answered
}

/// The main's Assembly section, as its agent reads it.
fn main_assembly(yard: &Yard) -> Value {
    yard.read("s1", &[])["yardLog"]["assembly"].clone()
}

/// The texts of the notices the Yard home keeps for `session`, the oldest first.
fn notices_of(yard: &Yard, session: &str) -> Vec<String> {
    let path = yard.scratch.home().join(".yard/notices.json");
    let kept: Value =
        fs::read_to_string(path).map_or(Value::Null, |text| serde_json::from_str(&text).unwrap());
    (kept[session].as_array().into_iter().flatten())
        .map(|notice| notice["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The brief of the main's station, as its agent asks for it.
fn main_brief(yard: &Yard) -> Value {
    let output = yard.run(&["assembly", "brief", "--session", "s1"]);
    document("assembly-brief", &output)
}

#[test]
fn a_gap_sent_back_sends_the_main_back_to_specify_with_the_gap_and_the_person_s_words_as_its_reason()
 {
    let (yard, shelf, share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let answers = json!([{"block": "gap", "labels": [SEND_BACK], "words": WORDS}]);
    let answered = answer(&yard, &git, &answers);
    let assembly = main_assembly(&yard);
    assert_eq!(assembly["station"], "specify", "{assembly}");
    let back = assembly["returns"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&back["from"], &back["to"]),
        (&json!("build"), &json!("specify"))
    );
    assert_eq!(back["returned"]["act"]["by"], ada());
    let reason = back["reason"].as_str().unwrap();
    for words in [
        PROMPT,
        "sub-assembly 1 (\"Keep a shelf\")",
        &format!("criterion `{ADDED}` (\"{ADDED_NAME}\")"),
    ] {
        assert!(reason.contains(words), "{words}: {reason}");
    }
    assert!(reason.ends_with(WORDS), "{reason}");
    // The gap reads as closed by the return, which names it.
    let raised = main_block(&yard, "gap");
    assert_eq!(back["gaps"], json!([raised["key"]]), "{back}");
    let closure = &raised["closure"];
    assert_eq!(closure["by"], "return", "{raised}");
    assert_eq!(closure["return"], back["key"]);
    assert_eq!(closure["act"]["by"], ada());
    // The main's sub-assemblies at work are paused, as for any return of the main to Specify.
    let reached = answered["subAssemblies"].as_array().unwrap();
    assert_eq!(reached.len(), 2, "{answered}");
    for ((tree, git), session) in [(&shelf, AGENT), (&share, SHARER)] {
        let sub = assembly_of(&yard, git, (tree, session));
        assert_eq!(sub["state"], "paused", "{sub}");
        assert_eq!(sub["pauses"][0]["return"], back["key"]);
    }
}

#[test]
fn a_gap_sent_back_keeps_a_notice_for_the_main_s_last_session_naming_the_gap_and_its_sub_assembly()
{
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let answers = json!([{"block": "gap", "labels": [SEND_BACK]}]);
    answer(&yard, &git, &answers);
    let told = notices_of(&yard, "s1");
    assert_eq!(told.len(), 1, "{told:?}");
    for words in [
        "was sent back to Specify by the person's answer to the gap `gap`",
        "that its sub-assembly 1 (\"Keep a shelf\") raised",
        PROMPT,
        "Its sub-assemblies at work are paused until its spec diff is approved again.",
    ] {
        assert!(told[0].contains(words), "{words}: {}", told[0]);
    }
}

#[test]
fn gaps_sent_back_together_send_the_main_back_once_naming_every_one() {
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let (code, written) = super::raised_by(
        &yard,
        &git,
        SHARER,
        &json!([gap("shared", 2, &[SERVED], SHARED)]),
    );
    assert_eq!(code, Some(0), "{written}");
    let answers = json!([{"block": "gap", "labels": [SEND_BACK]},
                         {"block": "shared", "labels": [SEND_BACK]}]);
    answer(&yard, &git, &answers);
    let assembly = main_assembly(&yard);
    let returns = assembly["returns"].as_array().unwrap();
    assert_eq!(returns.len(), 1, "{assembly}");
    let keys = json!([
        main_block(&yard, "gap")["key"],
        main_block(&yard, "shared")["key"]
    ]);
    assert_eq!(returns[0]["gaps"], keys);
    let reason = returns[0]["reason"].as_str().unwrap();
    for words in [PROMPT, SHARED, "sub-assembly 2 (\"Share it\")"] {
        assert!(reason.contains(words), "{words}: {reason}");
    }
}

#[test]
fn a_gap_set_aside_reads_closed_with_who_when_and_why_and_nothing_moves_or_pauses() {
    let (yard, shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let answers = json!([{"block": "gap", "labels": [SET_ASIDE], "words": WORDS}]);
    let answered = answer(&yard, &git, &answers);
    assert_eq!(answered.get("subAssemblies"), None, "{answered}");
    let closure = &main_block(&yard, "gap")["closure"];
    assert_eq!(closure["by"], "set-aside", "{closure}");
    assert_eq!(closure["act"]["by"], ada());
    assert!(closure["act"]["at"].is_string(), "{closure}");
    assert_eq!(closure["words"], WORDS);
    let assembly = main_assembly(&yard);
    assert_eq!(assembly["station"], "build", "{assembly}");
    assert_eq!(assembly["returns"], json!([]));
    let sub = assembly_of(&yard, &shelf.1, (&shelf.0, AGENT));
    assert_eq!(sub["station"], "build", "{sub}");
    assert_ne!(sub["state"], "paused");
    assert_eq!(sub["pauses"], json!([]));
}

#[test]
fn a_gap_answered_in_the_person_s_words_alone_reads_set_aside_with_them_and_leaves_the_brief() {
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let answers = json!([{"block": "gap", "labels": [], "words": WORDS}]);
    let answered = answer(&yard, &git, &answers);
    assert_eq!(answered.get("subAssemblies"), None, "{answered}");
    let closure = &main_block(&yard, "gap")["closure"];
    assert_eq!(closure["by"], "set-aside", "{closure}");
    assert_eq!(closure["act"]["by"], ada());
    assert_eq!(closure["words"], WORDS);
    let assembly = main_assembly(&yard);
    assert_eq!(assembly["station"], "build", "{assembly}");
    assert_eq!(assembly["returns"], json!([]));
    let brief = main_brief(&yard);
    assert_eq!(brief.get("gaps"), None, "{brief}");
    let text = brief["text"].as_str().unwrap();
    assert!(!text.contains("spec gaps"), "{text}");
}

#[test]
fn an_open_gap_is_in_the_brief_of_the_main_s_station_until_the_person_answers_it() {
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let brief = main_brief(&yard);
    let given = json!([{
        "key": main_block(&yard, "gap")["key"],
        "id": "gap",
        "prompt": PROMPT,
        "subAssembly": {"number": 1, "name": "Keep a shelf", "branch": SUB},
        "nodes": [{"key": ADDED, "kind": "criterion", "name": ADDED_NAME}],
    }]);
    assert_eq!(brief["gaps"], given, "{brief}");
    let text = brief["text"].as_str().unwrap();
    for words in [
        "## The spec gaps its sub-assemblies raised",
        "- `gap`, of sub-assembly 1 (\"Keep a shelf\")",
        &format!("criterion `{ADDED}`"),
        PROMPT,
    ] {
        assert!(text.contains(words), "{words}: {text}");
    }
    // Answered, it is in no later brief but as the reason of the return it started.
    answer(
        &yard,
        &git,
        &json!([{"block": "gap", "labels": [SEND_BACK]}]),
    );
    let brief = main_brief(&yard);
    assert_eq!(brief["station"]["id"], "specify", "{brief}");
    assert_eq!(brief.get("gaps"), None, "{brief}");
    let text = brief["text"].as_str().unwrap();
    assert!(!text.contains("spec gaps"), "{text}");
    assert!(
        brief["returned"]["reason"]
            .as_str()
            .unwrap()
            .contains(PROMPT)
    );
}

#[test]
fn a_gap_still_open_when_the_main_moves_on_is_in_the_brief_of_its_next_station() {
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let (code, written) = super::raised_by(
        &yard,
        &git,
        SHARER,
        &json!([gap("shared", 2, &[SERVED], SHARED)]),
    );
    assert_eq!(code, Some(0), "{written}");
    // The answer that sends the main back waits while the second gap does, until its agent
    // withdraws it unanswered: the main moves on to Specify with that gap still open.
    answer(
        &yard,
        &git,
        &json!([{"block": "gap", "labels": [SEND_BACK]}]),
    );
    assert_eq!(main_assembly(&yard)["station"], "build");
    let submission = written["submission"].as_str().unwrap();
    let args = ["withdraw", "--submission", submission];
    let (code, withdrawn) = in_tree(&yard, &git, (&yard.scratch, SHARER), ("withdraw", &args));
    assert_eq!(code, Some(0), "{withdrawn}");
    let brief = main_brief(&yard);
    assert_eq!(brief["station"]["id"], "specify", "{brief}");
    let ids: Vec<&Value> = (brief["gaps"].as_array().into_iter().flatten())
        .map(|gap| &gap["id"])
        .collect();
    assert_eq!(ids, ["shared"], "{brief}");
    let text = brief["text"].as_str().unwrap();
    assert!(text.contains(SHARED), "{text}");
    assert!(!text.contains("- `gap`, of sub-assembly 1"), "{text}");
}
