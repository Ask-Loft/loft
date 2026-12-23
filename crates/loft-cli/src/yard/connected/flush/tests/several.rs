//! One run over several addresses: the 5 minutes count from its start across them all, and one
//! result speaks for all.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;

use serde_json::Value;
use software_plant::YardServer;
use yardlog_store::home::Home;

use super::super::limits::MOST_TIME;
use super::super::sending::Flushed;
use super::super::settle::Failed;
use super::super::whole::Whole;
use super::super::{record, sweep};
use super::{Fresh, Stepping, WAIT, address, version};

/// Puts `count` entries for `endpoint` into the outbox of `home`, their keys ending in `group`.
fn put(home: &Home, endpoint: &str, group: u8, count: usize) {
    let dir = home.outbox_dir();
    fs::create_dir_all(&dir).unwrap();
    for n in 0..count {
        let key = format!("00000000-0000-7000-8000-{n:06}{group:06}");
        let entry = yardlog::codec::connected::entry::write(endpoint, &version(&key));
        fs::write(dir.join(format!("{key}.json")), entry).unwrap();
    }
}

#[test]
fn the_5_minutes_count_over_every_address_and_one_left_out_goes_first_in_the_next_run() {
    let fresh = Fresh::new("loft-several");
    let home = Home::at(&fresh.0);
    let servers = [YardServer::accepting(), YardServer::accepting()];
    let [first, second] = &servers;
    put(&home, &first.url(), 1, 40);
    put(&home, &second.url(), 2, 1);
    let run = |step| {
        let clock = Stepping {
            step,
            passed: Cell::new(Duration::ZERO),
        };
        let addresses = [first, second].map(|server| address(&server.url()));
        sweep(&home, addresses.into(), &clock, Ok(WAIT))
    };
    // The run reads the clock at 0 to set its limit, turns to the first address at 2 minutes and
    // takes a batch at 4; at 6 minutes, past the 5, it takes no more there and none elsewhere.
    let result = run(MOST_TIME / 5 * 2).fields();
    assert_eq!((first.requests().len(), second.requests().len()), (1, 0));
    assert_eq!(
        (&result["sent"], &result["remaining"]),
        (&Value::from(16), &Value::from(25))
    );
    assert_eq!(result["notBefore"], Value::Null);
    let recorded: Vec<String> = record::read_all(&home).into_keys().collect();
    assert_eq!(recorded, [first.url()]);
    run(MOST_TIME / 5 * 2);
    assert_eq!((first.requests().len(), second.requests().len()), (1, 1));
}

/// What a run came to at an address: `outcome`, with `waiting` entries left there and a pause
/// until `not_before`.
fn came_to(outcome: &'static str, waiting: &[&str], not_before: Option<u64>) -> (String, Flushed) {
    let flushed = Flushed {
        waiting: waiting.iter().map(|key| (*key).to_owned()).collect(),
        not_before,
        ..Flushed::quiet(outcome)
    };
    ("https://yard.example".to_owned(), flushed)
}

#[test]
fn the_outcome_is_failed_before_paused_before_sent_before_empty() {
    let order = ["failed", "paused", "sent", "empty"];
    for (place, first) in order.iter().enumerate() {
        for second in &order[place..] {
            for pair in [[first, second], [second, first]] {
                let each = pair.map(|outcome| came_to(outcome, &[], None));
                assert_eq!(Whole::of(each.into()).outcome, *first, "{pair:?}");
            }
        }
    }
}

#[test]
fn the_counts_are_sums_over_the_addresses_and_an_entry_counts_once_as_later_or_as_remaining() {
    let left = |waiting: &[&str], put_off: &[&str], held: &[&str], sent, dead| {
        let (endpoint, mut flushed) = came_to("sent", waiting, None);
        let keys = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
        flushed.put_off = keys(put_off)
            .into_iter()
            .map(|key| (key, String::new()))
            .collect();
        flushed.held = keys(held).into_iter().collect();
        (flushed.sent, flushed.dead) = (sent, dead);
        (endpoint, flushed)
    };
    // `b` was marked `later` before the run and again in it.
    let fields = Whole::of(vec![
        left(&["a", "b", "c", "d"], &["b"], &["b", "c"], 5, 1),
        left(&["e", "f", "g", "h", "i"], &["e"], &["f"], 20, 2),
    ])
    .fields();
    let counts = ["sent", "remaining", "later", "dead"].map(|name| fields[name].clone());
    assert_eq!(counts, [25, 5, 4, 3].map(Value::from));
}

#[test]
fn no_request_is_held_back_while_an_address_that_is_not_paused_has_an_entry_to_send() {
    let not_before = |each: Vec<(String, Flushed)>| Whole::of(each).fields()["notBefore"].clone();
    let time = |seconds| {
        Value::from(
            yardlog::Time::from_unix_seconds(seconds)
                .unwrap()
                .to_string(),
        )
    };
    let paused = |keys: &[&str], until| came_to("paused", keys, Some(until));
    assert_eq!(
        not_before(vec![paused(&["a"], 90), paused(&["b"], 60)]),
        time(60)
    );
    assert_eq!(
        not_before(vec![paused(&["a"], 90), came_to("sent", &["b"], None)]),
        Value::Null
    );
    // An address with nothing to send, or with versions put off alone, holds nothing up.
    assert_eq!(
        not_before(vec![paused(&["a"], 90), paused(&[], 60)]),
        time(90)
    );
    let mut put_off = came_to("sent", &["b"], None);
    put_off.1.held = BTreeSet::from(["b".to_owned()]);
    assert_eq!(not_before(vec![paused(&["a"], 90), put_off]), time(90));
    // A pause with nothing left to send still keeps whoever starts the next run away.
    assert_eq!(not_before(vec![paused(&[], 60)]), time(60));
    assert_eq!(not_before(vec![came_to("sent", &[], None)]), Value::Null);
}

#[test]
fn an_error_names_its_address_escaped_only_where_the_run_has_several() {
    let failed = || {
        let hostile = crate::escaped::HOSTILE;
        let (_, mut flushed) = came_to("failed", &[], None);
        flushed.failed = vec![Failed::yard_server("500".to_owned())];
        (hostile.to_owned(), flushed)
    };
    let alone = Whole::of(vec![failed()]);
    assert_eq!(alone.errors()[0]["message"], "500");
    let whole = Whole::of(vec![failed(), came_to("sent", &[], None)]);
    let expected = format!("{}: 500", crate::escaped::Escaped(crate::escaped::HOSTILE));
    assert_eq!(whole.errors()[0]["message"], expected);
    assert!(crate::escaped::shown(&whole.line()), "{}", whole.line());
}
