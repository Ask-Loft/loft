//! The page server's receipt for a post of events: whether it took every one, and which of those
//! it rejected it would reject however often they are sent.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use yardlog_store::home::Home;

use crate::yard::session::event::Event;
use crate::yard::session::event_ids::Receipts;
use crate::yard::session::totals;

/// The events of a post the page server did not take, each by its place in the post.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Untaken {
    /// Those it may take when they are posted again.
    pub again: BTreeSet<usize>,
    /// Those it would reject however often they are posted.
    pub never: BTreeSet<usize>,
}

/// What of the `events` posted the page server's `receipt` says it did not take: none where the
/// receipt says nothing, as one that is missing or cut short does.
pub fn untaken(home: &Home, events: &[Value], receipt: &[u8]) -> Option<Untaken> {
    let rejected = rejected(receipt, events.len())?;
    let unreadable = |index: &usize| Event::read(&events[*index]).is_err();
    let mut never: BTreeSet<usize> = rejected.iter().copied().filter(unreadable).collect();
    never.extend(collisions(home, events, &rejected));
    let again = rejected.difference(&never).copied().collect();
    Some(Untaken { again, never })
}

/// The indices of the events `receipt`, the page server's answer to a post of `sent` events, says
/// it rejected: empty where it took every one. None where it does not account for each event once,
/// as recorded, an event it had recorded before included, as skipped or as rejected: such a
/// receipt says nothing.
pub fn rejected(receipt: &[u8], sent: usize) -> Option<BTreeSet<usize>> {
    let receipt: Map<String, Value> = serde_json::from_slice(receipt).ok()?;
    let count = |field: &str| receipt.get(field).and_then(Value::as_u64);
    let listed = receipt.get("rejected")?.as_array()?;
    let index = |entry: &Value| usize::try_from(entry.get("index")?.as_u64()?).ok();
    let rejected: BTreeSet<usize> = listed.iter().map(index).collect::<Option<_>>()?;
    let accounted = count("recorded")?
        .checked_add(count("skipped")?)?
        .checked_add(u64::try_from(rejected.len()).ok()?)?;
    let whole = rejected.len() == listed.len()
        && rejected.iter().all(|index| *index < sent)
        && accounted == u64::try_from(sent).ok()?;
    whole.then_some(rejected)
}

/// Those of the `rejected` among `events` whose id their session's event log on this machine
/// holds with another payload, so that no retry is ever taken. One rejected for any other
/// reason, such as a log that could not be written, may still be.
pub fn collisions(home: &Home, events: &[Value], rejected: &BTreeSet<usize>) -> Vec<usize> {
    let mut logs: BTreeMap<String, Receipts> = BTreeMap::new();
    let mut collides = |index: usize| {
        let Ok(event) = Event::read(&events[index]) else {
            return false;
        };
        let log = logs
            .entry(event.session_key())
            .or_insert_with_key(|key| totals::replay(home, key, |_| {}));
        log.contains(event.receipt.as_ref()).is_err()
    };
    let rejected = rejected.iter().copied();
    rejected.filter(|index| collides(*index)).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::rejected;

    #[test]
    fn only_a_receipt_that_took_every_event_sent_accepts_the_batch() {
        let taken = br#"{"recorded":2,"skipped":1,"rejected":[],"repeated":[1]}"#;
        assert_eq!(rejected(taken, 3), Some(BTreeSet::new()));
        for (case, receipt) in [
            (
                "a rejected event",
                &br#"{"recorded":3,"skipped":0,"rejected":[{"index":2}]}"#[..],
            ),
            (
                "fewer events taken",
                br#"{"recorded":2,"skipped":0,"rejected":[]}"#,
            ),
            (
                "more events taken",
                br#"{"recorded":4,"skipped":0,"rejected":[]}"#,
            ),
            ("no rejected list", br#"{"recorded":3,"skipped":0}"#),
            (
                "a rejected object",
                br#"{"recorded":3,"skipped":0,"rejected":{}}"#,
            ),
            ("no skipped count", br#"{"recorded":3,"rejected":[]}"#),
            (
                "a negative count",
                br#"{"recorded":4,"skipped":-1,"rejected":[]}"#,
            ),
            (
                "a count as text",
                br#"{"recorded":"3","skipped":0,"rejected":[]}"#,
            ),
            (
                "counts that overflow",
                br#"{"recorded":18446744073709551615,"skipped":4,"rejected":[]}"#,
            ),
            ("a list", br"[]"),
            ("no JSON", b"recorded"),
            ("nothing", b""),
        ] {
            assert_eq!(rejected(receipt, 3), None, "{case}");
        }
    }

    #[test]
    fn the_events_a_receipt_rejects_are_read_only_where_it_accounts_for_each_event_once() {
        let some = br#"{"recorded":1,"skipped":0,"rejected":[{"index":2},{"index":0}]}"#;
        assert_eq!(rejected(some, 3), Some(BTreeSet::from([0, 2])));
        for (case, receipt) in [
            (
                "an index past the events",
                &br#"{"recorded":2,"skipped":0,"rejected":[{"index":3}]}"#[..],
            ),
            (
                "one event rejected twice",
                br#"{"recorded":1,"skipped":0,"rejected":[{"index":1},{"index":1}]}"#,
            ),
            (
                "a rejection of no event",
                br#"{"recorded":2,"skipped":0,"rejected":[{"message":"no"}]}"#,
            ),
        ] {
            assert_eq!(rejected(receipt, 3), None, "{case}");
        }
    }
}
