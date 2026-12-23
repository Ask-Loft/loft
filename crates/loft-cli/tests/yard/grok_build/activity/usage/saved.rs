//! What is taken from the Terminal UI's `usage.json`: the one turn the stop names, where the file holds
//! together, and never from anywhere but the session's own file in Grok's home.

use std::fs;

use serde_json::{Value, json};

use super::super::super::native::{Client, merged};
use super::super::super::{HOOK, SECRET, keeps_none_of, queued, reply, requests, told, with};
use super::store::{MODEL, Store, model, turn};
use super::{TOOK, one, prompted, spent, waiting};
use crate::common::stderr;
use crate::common::yard::Yard;

const TERMINAL: Client = Client::Terminal;

fn stops(yard: &Yard) {
    reply(yard, &TERMINAL.stop(yard, "s2", "turn-one"));
}

/// The groups the turn leaves where `writes` saved its usage.
fn told_of(writes: impl FnOnce(&Yard, &Store)) -> Vec<Value> {
    let yard = prompted(TERMINAL);
    writes(&yard, &Store::of(&yard, "s2"));
    stops(&yard);
    let events = queued(&yard, TERMINAL.host(), "s2");
    assert_eq!(told(&events).last().unwrap(), "turn.end");
    keeps_none_of(&yard, &[SECRET]);
    requests(&events).into_iter().cloned().collect()
}

/// [`told_of`] a file whose one turn is `turn`.
fn of_turn(turn: &Value) -> Vec<Value> {
    told_of(|_, store| store.saves(std::slice::from_ref(turn)))
}

/// The turn that took [`TOOK`].
fn whole() -> Value {
    turn("turn-one", &[model(MODEL, TOOK, 1)])
}

/// The turn that took [`TOOK`] with the `field` of the turn and of its one model set to `value`, or left out.
fn both(field: &str, value: Option<&Value>) -> Value {
    let mut turn = whole();
    let own = turn["modelUsage"][MODEL].take();
    turn["modelUsage"][MODEL] = with(own, &[(field, value.cloned())]);
    with(turn, &[(field, value.cloned())])
}

#[test]
fn each_model_of_the_turn_has_a_group_with_its_calls_and_neither_total_is_told_of() {
    let shares = [model("one", TOOK, 2), model("two", [200, 50, 20, 6], 3)];
    let told = of_turn(&turn("turn-one", &shares));
    let told: Vec<_> = (told.iter())
        .map(|group| (&group["model"], &group["group"], group["tokens"].clone()))
        .collect();
    let (one, two) = (spent(74, 33, 0, 19), spent(130, 50, 20, 6));
    assert_eq!(
        told,
        [
            (&json!("one"), &json!({"calls": 2}), one),
            (&json!("two"), &json!({"calls": 3}), two),
        ]
    );
}

#[test]
fn a_session_with_no_file_or_no_usage_of_the_turn_adds_nothing_and_is_never_told_of_later() {
    let yard = prompted(TERMINAL);
    stops(&yard);
    // The file comes late, and with the next turn's.
    let store = Store::of(&yard, "s2");
    store.saves(&[whole()]);
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), []);
    reply(&yard, &TERMINAL.prompt(&yard, "s2", "turn-two"));
    reply(&yard, &TERMINAL.stop(&yard, "s2", "turn-two"));
    assert_eq!(waiting(&yard, TERMINAL), []);
}

#[test]
fn a_turn_saved_under_a_placeholder_or_with_no_calls_adds_nothing() {
    for id in ["failed:turn-one", "unfinished:turn-one", "turn-One", "turn"] {
        let turn = turn(id, &[model(MODEL, TOOK, 1)]);
        assert_eq!(of_turn(&turn), Vec::<Value>::new(), "{id}");
    }
    let none = turn("turn-one", &[model(MODEL, [0; 4], 0)]);
    assert_eq!(of_turn(&none), Vec::<Value>::new());
    // Even where the hook itself gives the placeholder for its prompt.
    for id in ["failed:1", "unfinished:1"] {
        let yard = prompted(TERMINAL);
        Store::of(&yard, "s2").saves(&[turn(id, &[model(MODEL, TOOK, 1)])]);
        reply(&yard, &TERMINAL.prompt(&yard, "s2", id));
        reply(&yard, &TERMINAL.stop(&yard, "s2", id));
        assert_eq!(waiting(&yard, TERMINAL), [], "{id}");
    }
}

#[test]
fn a_count_the_file_leaves_out_stays_unavailable_and_calls_left_out_are_unknown() {
    for (field, expected) in [
        (
            "inputTokens",
            json!({"cacheRead": 33, "cacheWrite": 0, "output": 19}),
        ),
        ("cachedReadTokens", json!({"cacheWrite": 0, "output": 19})),
        (
            "cacheCreationTokens",
            json!({"cacheRead": 33, "output": 19}),
        ),
        (
            "outputTokens",
            json!({"input": 74, "cacheRead": 33, "cacheWrite": 0}),
        ),
    ] {
        for value in [None, Some(&json!(null))] {
            let [group] = &of_turn(&both(field, value))[..] else {
                panic!("{field}");
            };
            assert_eq!(group["tokens"], expected, "{field}");
        }
    }
    for field in ["modelCalls", "totalTokens", "reasoningTokens"] {
        let [group] = &of_turn(&both(field, None))[..] else {
            panic!("{field}");
        };
        assert_eq!(group["tokens"], spent(74, 33, 0, 19), "{field}");
        let calls = if field == "modelCalls" {
            json!({})
        } else {
            json!({"calls": 1})
        };
        assert_eq!(group["group"], calls);
    }
    // A turn that says no models is one group of no known model.
    for models in [None, Some(json!(null)), Some(json!({}))] {
        let turn = with(whole(), &[("modelUsage", models)]);
        let [group] = &of_turn(&turn)[..] else {
            panic!("{turn}");
        };
        assert_eq!(group["tokens"], spent(74, 33, 0, 19));
        assert!(group.get("model").is_none(), "{group}");
    }
}

#[test]
fn reasoning_counts_once_in_the_output_whether_the_client_put_it_there_or_beside_it() {
    let turn = |total: u64| {
        let mut turn = both("reasoningTokens", Some(&json!(4)));
        turn["totalTokens"] = json!(total);
        turn["modelUsage"][MODEL]["totalTokens"] = json!(total);
        of_turn(&turn)
    };
    for (total, output) in [(126, 19), (130, 23)] {
        let told = turn(total);
        assert_eq!(told[0]["tokens"]["output"], output, "{total}");
    }
    assert_eq!(turn(128), Vec::<Value>::new());
}

#[test]
fn a_turn_whose_counts_are_none_or_contradict_each_other_adds_nothing() {
    let mut bad = Vec::new();
    for field in [
        "inputTokens",
        "outputTokens",
        "cachedReadTokens",
        "cacheCreationTokens",
        "reasoningTokens",
        "totalTokens",
        "modelCalls",
    ] {
        for value in [
            json!(-1),
            json!(1.5),
            json!("SECRET"),
            json!(9_007_199_254_740_992_u64),
            json!({}),
        ] {
            bad.push(both(field, Some(&value)));
        }
        // The turn's own count is not what its model's come to.
        bad.push(merged(whole(), &json!({ field: 1000 })));
    }
    // More of the input was cached than there was.
    bad.push(turn("turn-one", &[model(MODEL, [32, 33, 0, 19], 1)]));
    // Tokens that no request took, and requests that took none beside a model that did.
    bad.push(turn("turn-one", &[model(MODEL, TOOK, 0)]));
    // Models whose sum no number holds, and more models than a turn can have.
    let most = [9_007_199_254_740_991, 0, 0, 0];
    bad.push(turn(
        "turn-one",
        &[model("one", most, 1), model("two", most, 1)],
    ));
    let many: Vec<_> = (0..65)
        .map(|at| model(&format!("m{at}"), TOOK, 1))
        .collect();
    bad.push(turn("turn-one", &many));
    for models in [
        json!([]),
        json!("SECRET"),
        json!({ MODEL: 7 }),
        json!({ MODEL: null }),
    ] {
        bad.push(merged(whole(), &json!({ "modelUsage": models })));
    }
    let yard = prompted(TERMINAL);
    let store = Store::of(&yard, "s2");
    for (at, turn) in bad.into_iter().enumerate() {
        let id = format!("bad-{at}");
        let turn = merged(turn, &json!({ "turnId": id }));
        reply(&yard, &TERMINAL.prompt(&yard, "s2", &id));
        store.saves(std::slice::from_ref(&turn));
        reply(&yard, &TERMINAL.stop(&yard, "s2", &id));
        assert_eq!(waiting(&yard, TERMINAL), [], "{turn}");
    }
    keeps_none_of(&yard, &[SECRET]);
    // A turn whose counts agree is told of in the same session.
    reply(&yard, &TERMINAL.prompt(&yard, "s2", "turn-one"));
    store.saves(&[whole()]);
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), one("turn-one"));
}

#[test]
fn a_file_that_does_not_read_or_is_not_the_session_s_adds_nothing_and_a_name_that_is_none_leaks_nothing()
 {
    let nothing = |why: &str, write: &dyn Fn(&Store)| {
        assert_eq!(
            told_of(|_, store| write(store)),
            Vec::<Value>::new(),
            "{why}"
        );
    };
    let file = |session: Value, turns: Value| json!({"sessionId": session, "turns": turns});
    for session in [json!("s3"), json!("S2"), json!(null), json!(["s2"])] {
        let whole = file(session, json!([whole()]));
        nothing("another session's", &|store| store.writes(&whole));
    }
    let twice = [whole(), whole()];
    nothing("the turn twice", &|store| store.saves(&twice));
    for turns in [json!(null), json!({}), json!([7]), json!([])] {
        let whole = file(json!("s2"), turns);
        nothing("no turns", &|store| store.writes(&whole));
    }
    let text = file(json!("s2"), json!([whole()])).to_string();
    let again = text.replacen("\"inputTokens\"", "\"inputTokens\":1,\"inputTokens\"", 1);
    let cut = &text[..text.len() - 2];
    for text in ["", "SECRET", "[]", cut, &again, &format!("{text}{text}")] {
        nothing(text, &|store| fs::write(&store.path, text).unwrap());
    }
    nothing("too much", &|store| {
        let space = " ".repeat(4 * 1024 * 1024);
        fs::write(&store.path, format!("{text}{space}")).unwrap();
    });
    nothing("no text", &|store| {
        fs::write(&store.path, [0xff, 0xfe]).unwrap();
    });
    nothing("a folder", &|store| fs::create_dir(&store.path).unwrap());
    // A turn beside it that says nothing usable hides nothing.
    let beside = merged(whole(), &json!({"turnId": null, "inputTokens": "SECRET"}));
    let told = told_of(|_, store| store.saves(&[beside, whole()]));
    assert_eq!(told[0]["tokens"], spent(74, 33, 0, 19));
    // Tokens whose model has no name that can be shown are told of without it.
    for name in ["SECRET words", "", "auto"] {
        let told = of_turn(&turn("turn-one", &[model(name, TOOK, 1)]));
        assert_eq!(told[0]["tokens"], spent(74, 33, 0, 19), "{name}");
        assert!(told[0].get("model").is_none(), "{told:?}");
    }
}

#[test]
fn only_grok_s_own_home_is_read_and_no_path_of_the_hook_is() {
    // The project and the folder of the transcript hold one too.
    let yard = prompted(TERMINAL);
    let elsewhere = yard.scratch.home().join("elsewhere");
    for home in [&yard.scratch.0.join(".grok"), &elsewhere] {
        Store::in_home(home, "s2").saves(&[whole()]);
    }
    let session = elsewhere.join("agent-host/sessions/s2");
    let paths = json!({"transcriptPath": session.join("usage.json"),
        "transcript_path": session.join("transcript.jsonl"), "usagePath": session});
    let stop = merged(TERMINAL.stop(&yard, "s2", "turn-one"), &paths);
    reply(&yard, &stop);
    assert_eq!(waiting(&yard, TERMINAL), []);
    // The home the client's own variable names is, and one that is no absolute path is none.
    let under = |home: &str| {
        let yard = prompted(TERMINAL);
        let stop = TERMINAL.stop(&yard, "s2", "turn-one");
        let named = yard.scratch.home().join("named");
        Store::in_home(&named, "s2").saves(&[whole()]);
        Store::in_home(&yard.scratch.0.join("relative"), "s2").saves(&[whole()]);
        let home = home.replace("NAMED", named.to_str().unwrap());
        let output = yard.run_with_under(&HOOK, &stop.to_string(), &[("GROK_HOME", &home)]);
        assert!(output.status.success(), "{}", stderr(&output));
        waiting(&yard, TERMINAL)
    };
    assert_eq!(under("NAMED"), one("turn-one"));
    assert_eq!(under("relative"), []);
    assert_eq!(under(""), []);
}

#[test]
fn a_file_is_read_as_it_is_and_left_as_it_was() {
    let yard = prompted(TERMINAL);
    let store = Store::of(&yard, "s2");
    store.saves(&[whole()]);
    let folder = store.path.parent().unwrap();
    let held = || {
        let files = fs::read_dir(folder).unwrap();
        let names: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
        let written = store.path.metadata().unwrap().modified().unwrap();
        (names, written, fs::read(&store.path).unwrap())
    };
    let before = held();
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), one("turn-one"));
    assert_eq!(held(), before);
}

#[cfg(unix)]
#[test]
fn no_link_below_grok_s_home_is_followed_and_nothing_but_a_file_is_waited_for() {
    use std::os::unix::fs::symlink;

    use super::super::super::privacy::Watched;

    // Each step of the way to the file, as a link to what holds the turn.
    for linked in [
        "agent-host",
        "agent-host/sessions",
        "agent-host/sessions/s2",
        "agent-host/sessions/s2/usage.json",
    ] {
        let yard = prompted(TERMINAL);
        let (home, real) = (
            yard.scratch.home().join(".grok"),
            yard.scratch.home().join("real"),
        );
        Store::in_home(&real, "s2").saves(&[whole()]);
        fs::create_dir_all(home.join(linked).parent().unwrap()).unwrap();
        symlink(real.join(linked), home.join(linked)).unwrap();
        stops(&yard);
        assert_eq!(waiting(&yard, TERMINAL), [], "{linked}");
    }
    // A home the person keeps elsewhere through a link of their own is theirs all the same.
    let yard = prompted(TERMINAL);
    let real = yard.scratch.home().join("real");
    Store::in_home(&real, "s2").saves(&[whole()]);
    symlink(&real, yard.scratch.home().join(".grok")).unwrap();
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), one("turn-one"));
    // A pipe could keep the hook waiting for whoever writes to it.
    let yard = prompted(TERMINAL);
    let pipe = Watched::at(Store::of(&yard, "s2").path);
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), []);
    assert!(!pipe.was_read());
}

#[cfg(unix)]
#[test]
fn no_transcript_beside_the_file_is_opened() {
    use super::super::super::privacy::Watched;

    let yard = prompted(TERMINAL);
    let store = Store::of(&yard, "s2");
    let beside = store.path.with_file_name("transcript.jsonl");
    let transcript = Watched::at(beside);
    store.saves(&[whole()]);
    stops(&yard);
    assert_eq!(waiting(&yard, TERMINAL), one("turn-one"));
    assert!(!transcript.was_read());
}
