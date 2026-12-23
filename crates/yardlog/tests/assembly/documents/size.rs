//! The size of an Assembly's work, which its intent holds: S, M, L or XL, whether it came from
//! history or from the reach, and the reach the agent estimated.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::codec::ROOT;
use yardlog::input::read_batch;
use yardlog::record::intent::{Reach, Size, SizeSource, Sizing};

use super::intent::{held, whole};
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{read_back, send, started, write};
use crate::common::{context, main_agent};

/// The five figures of a reach, as an intent names them.
const FIGURES: [&str; 5] = ["features", "requirements", "criteria", "parts", "tasks"];

/// The size `size` from history, with the reach `figures` gives, in the order of [`FIGURES`].
fn sizing(size: &str, figures: [u32; 5]) -> Value {
    let reach: serde_json::Map<String, Value> = (FIGURES.into_iter().zip(figures))
        .map(|(name, figure)| (name.to_owned(), json!(figure)))
        .collect();
    json!({"size": size, "source": "history", "reach": reach})
}

/// `log` as an earlier `loft` wrote it, which recorded no criteria in a reach.
fn without_criteria(log: &YardLog) -> YardLog {
    let files: BTreeMap<String, String> = (log.files().into_iter())
        .map(|(name, text)| {
            let kept = (text.split_inclusive('\n'))
                .filter(|line| !line.trim_start().starts_with("criteria:"))
                .collect();
            (name, kept)
        })
        .collect();
    YardLog::read(files[ROOT].as_bytes(), |name| {
        files.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap()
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
            criteria: Some(40),
            parts: 3,
            tasks: 12,
        }),
    };
    assert_eq!(held(&log).size, Some(expected));
    assert_eq!(read_back(&log), log);
    let mut batch = whole();
    batch["size"] = sizing("S", [0, 1, 3, 0, 2]);
    send(&mut log, &json!([batch]), 2);
    let size = held(&log).size.unwrap();
    assert_eq!((size.size, size.source), (Size::Small, SizeSource::History));
    let figures = size.reach.map(|reach| (reach.requirements, reach.criteria));
    assert_eq!(figures, Some((1, Some(3))));
    assert_eq!(read_back(&log), log);
}

#[test]
fn a_reach_an_earlier_loft_recorded_without_criteria_reads_without_them() {
    let mut log = started();
    write(&mut log, &json!([whole()]), &context(&main_agent(), 1));
    let files = log.files();
    assert!(
        files.iter().any(|(_, text)| text.contains("criteria: 40")),
        "{files:?}"
    );
    let earlier = without_criteria(&log);
    let reach = held(&earlier).size.and_then(|sizing| sizing.reach);
    let recorded = held(&log).size.and_then(|sizing| sizing.reach).unwrap();
    assert_eq!(
        reach,
        Some(Reach {
            criteria: None,
            ..recorded
        })
    );
    let files = earlier.files();
    assert!(
        files.iter().all(|(_, text)| !text.contains("criteria")),
        "written again, it holds none: {files:?}"
    );
    assert_eq!(read_back(&earlier), earlier);
}

#[test]
fn a_size_kept_from_an_earlier_version_is_not_refused_for_a_reach_that_holds_no_criteria() {
    let mut log = started();
    write(&mut log, &json!([whole()]), &context(&main_agent(), 1));
    let mut log = without_criteria(&log);
    let before = held(&log).size;
    assert_eq!(before.and_then(|sizing| sizing.reach?.criteria), None);
    let mut again = whole();
    again.as_object_mut().unwrap().remove("size");
    again["markdown"] = json!("Books lie on the wet floor.");
    send(&mut log, &json!([again]), 2);
    assert_eq!(held(&log).size, before);
}

#[test]
fn a_reach_that_leaves_out_a_figure_is_refused_naming_the_figure_and_saying_to_size_the_work() {
    for figure in FIGURES {
        let mut batch = whole();
        let reach = batch["size"]["reach"].as_object_mut().unwrap();
        assert!(reach.remove(figure).is_some(), "{figure}");
        let found = unread(&json!([batch]));
        let field = format!("size.reach.{figure}");
        assert!(says(&found, &field, "is required"), "{figure}: {found:?}");
        assert!(
            says(
                &found,
                &field,
                "size the work with `loft yard assembly size`"
            ),
            "{figure}: {found:?}"
        );
        assert_eq!(found.len(), 1, "{figure}: {found:?}");
    }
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
