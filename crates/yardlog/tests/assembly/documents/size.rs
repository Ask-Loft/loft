//! The size of an Assembly's work, which its intent holds: S, M, L or XL, whether it came from
//! history or from the reach, and the reach the agent estimated.

use serde_json::{Value, json};
use yardlog::input::read_batch;
use yardlog::record::intent::{Reach, Size, SizeSource, Sizing};

use super::intent::{held, whole};
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{read_back, send, started, write};
use crate::common::{context, main_agent};

/// The size `size` from history, with the reach `figures` gives.
fn sizing(size: &str, figures: [u32; 4]) -> Value {
    let [features, requirements, parts, tasks] = figures;
    json!({"size": size, "source": "history",
           "reach": {"features": features, "requirements": requirements, "parts": parts,
                     "tasks": tasks}})
}

/// The faults by which reading `batch` refuses it, each as its field and its message.
pub(super) fn unread(batch: &Value) -> Vec<(String, String)> {
    (read_batch(batch).unwrap_err().into_iter())
        .map(|fault| (fault.field, fault.message))
        .collect()
}

#[test]
fn an_intent_holds_its_size_where_it_came_from_and_the_reach_it_was_sized_by() {
    let mut log = started();
    write(&mut log, &json!([whole()]), &context(&main_agent(), 1));
    let expected = Sizing {
        size: Size::Large,
        source: SizeSource::Reach,
        reach: Some(Reach {
            features: 6,
            requirements: 20,
            parts: 3,
            tasks: 12,
        }),
    };
    assert_eq!(held(&log).size, Some(expected));
    assert_eq!(read_back(&log), log);
    let mut batch = whole();
    batch["size"] = sizing("S", [0, 1, 0, 2]);
    send(&mut log, &json!([batch]), 2);
    let size = held(&log).size.unwrap();
    assert_eq!((size.size, size.source), (Size::Small, SizeSource::History));
    assert_eq!(size.reach.map(|reach| reach.requirements), Some(1));
    assert_eq!(read_back(&log), log);
}

#[test]
fn an_intent_written_again_without_a_size_keeps_the_size_it_held() {
    let mut log = started();
    write(&mut log, &json!([whole()]), &context(&main_agent(), 1));
    let before = held(&log).size;
    assert!(before.is_some());
    let mut again = whole();
    again["size"] = Value::Null;
    again["markdown"] = json!("Books lie on the wet floor.");
    write(&mut log, &json!([again]), &context(&main_agent(), 2));
    assert_eq!(held(&log).size, before);
}

#[test]
fn an_intent_sent_without_a_size_is_refused_saying_to_size_the_work_and_its_draft_is_written() {
    let mut batch = whole();
    batch["size"] = Value::Null;
    let found = refused_sent(&started(), &json!([batch]));
    assert!(
        says(
            &found,
            "size",
            "size the work with `loft yard assembly size`"
        ),
        "{found:?}"
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let mut log = started();
    write(&mut log, &json!([batch]), &context(&main_agent(), 1));
    assert_eq!(held(&log).size, None);
    assert_eq!(read_back(&log), log);
}

#[test]
fn a_size_other_than_the_four_is_refused_naming_the_four_even_in_a_draft() {
    for size in [json!("XXL"), json!("m"), json!(3)] {
        let mut batch = whole();
        batch["size"]["size"] = size.clone();
        let found = unread(&json!([batch]));
        assert!(
            says(&found, "size.size", "is not one of `S`, `M`, `L`, `XL`"),
            "{size}: {found:?}"
        );
        assert!(
            says(&found, "size.size", "loft yard assembly size"),
            "{size}: {found:?}"
        );
    }
}

#[test]
fn a_size_is_given_whole_with_where_it_came_from_and_each_figure_of_its_reach() {
    let reach = json!({"features": 1, "requirements": 1, "parts": 1, "tasks": 1});
    let cases = [
        (json!({"size": "M", "reach": reach}), "size.source"),
        (json!({"size": "M", "source": "a guess"}), "size.source"),
        (
            json!({"size": "M", "source": "split", "reach": reach}),
            "size.source",
        ),
        (json!({"size": "M", "source": "reach"}), "size.reach"),
        (json!({"source": "reach", "reach": reach}), "size.size"),
        (
            json!({"size": "M", "source": "reach",
                   "reach": {"features": -1, "requirements": 1, "parts": 1, "tasks": 1}}),
            "size.reach.features",
        ),
        (
            json!({"size": "M", "source": "reach",
                   "reach": {"features": 1, "requirements": 1.5, "parts": 1}}),
            "size.reach.requirements",
        ),
        (
            json!({"size": "M", "source": "reach",
                   "reach": {"features": 1, "requirements": 1, "parts": 1}}),
            "size.reach.tasks",
        ),
        (json!("L"), "size"),
    ];
    for (size, field) in cases {
        let mut batch = whole();
        batch["size"] = size.clone();
        let found = unread(&json!([batch]));
        assert!(found.iter().any(|(at, _)| at == field), "{size}: {found:?}");
    }
}
