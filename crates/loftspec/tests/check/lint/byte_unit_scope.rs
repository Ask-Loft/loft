//! `V2-014` (F-21): which units a definition settles, and which texts may give one: a count in
//! parentheses after a multiplied unit gives none, and a decision gives one only where it is
//! accepted, outside the options it did not select. And how a rate per second and a Quality
//! Attribute's unit are read.

use loftspec::ids::OptionId;
use loftspec::inspect::lint::Finding;
use loftspec::model::decision::DecisionState;

use super::byte_unit_definitions::{termed, with_text, with_text_stating};
use super::byte_units::{FEATURE, beside_binary, byte_units, named, one, with_bodies, with_units};
use crate::common::decisions::{decision, set_state, superseded};
use crate::common::key;

/// The text the tests below place where a definition may or may not count.
const DEFINES_MB: &str = "MB = 1,000,000 bytes.";

#[test]
fn a_definition_settles_only_the_units_of_its_own_power() {
    for document in with_text("kB = 1,000 bytes.") {
        assert!(named(&document).contains(&one(FEATURE, "MB")[0]));
    }
    for document in with_text_stating("A page holds 5 kB.", "KB = 1,000 bytes.") {
        assert_eq!(byte_units(&document), Vec::<Finding>::new());
    }
    for document in with_text_stating("A page holds 5 MB, a book 2 GB.", "1 MB = 10^6 bytes.") {
        assert_eq!(named(&document), one(FEATURE, "GB"));
        let message = &byte_units(&document)[0].message;
        assert!(
            message.ends_with("the document does not define GB."),
            "{message}"
        );
    }
    let both = "KB = 1,024 bytes. MB = 1,000,000 bytes.";
    for document in with_text_stating("A page holds 5 KB, a book 2 MB.", both) {
        assert_eq!(byte_units(&document), Vec::<Finding>::new());
    }
}

#[test]
fn a_power_given_both_values_is_defined_by_neither() {
    for (unit, first, second) in [
        ("MB", "MB = 1,000,000 bytes.", "MB = 1,048,576 bytes."),
        ("KB", "kB = 1,000 bytes.", "A KB is 1,024 bytes."),
        (
            "MB",
            "Sizes are in MB (10^6 bytes).",
            "A megabyte is 2^20 bytes.",
        ),
    ] {
        let stated = format!("A page holds 5 {unit}.");
        let mut apart = beside_binary(&stated);
        apart.components[0].component.details.body = Some(first.to_owned());
        decision(&mut apart).context = second.to_owned();
        let mut together = beside_binary(&stated);
        together.components[0].component.details.body = Some(format!("{first}\n\n{second}"));
        for document in [apart, together] {
            assert_eq!(named(&document), one(FEATURE, unit), "{first} {second}");
        }
    }
    let mut document = termed("MB", "1,048,576 bytes.");
    document.components[0].component.details.body = Some(DEFINES_MB.to_owned());
    assert_eq!(named(&document), one(FEATURE, "MB"));
    let message = &byte_units(&document)[0].message;
    assert!(
        message.contains("gives MB both 1000^2 and 1024^2 bytes"),
        "{message}"
    );
    let mut agreed = beside_binary("A page holds 5 MB.");
    agreed.components[0].component.details.body = Some(DEFINES_MB.to_owned());
    decision(&mut agreed).context = "A megabyte is 10^6 bytes.".to_owned();
    assert_eq!(byte_units(&agreed), Vec::<Finding>::new());
}

#[test]
fn a_count_in_parentheses_after_a_multiplied_unit_defines_nothing() {
    for text in [
        "A 2 MB (2^20 bytes) buffer.",
        "A 64 MB (1,000,000 bytes) cache.",
        "A 1.5 MB (10^6 bytes) page.",
        "A .1 MB (10^6 bytes) page.",
        "A 0,1 MB (10^6 bytes) page.",
        "Pages of 2 megabytes (2^20 bytes) each.",
    ] {
        for document in with_text(text) {
            assert!(named(&document).contains(&one(FEATURE, "MB")[0]), "{text}");
        }
    }
    for text in [
        "A 1 MB (10^6 bytes) page.",
        "A 1-MB (2^20 bytes) page.",
        "Sizes are in MB (10^6 bytes).",
    ] {
        for document in with_text(text) {
            assert_eq!(byte_units(&document), Vec::<Finding>::new(), "{text}");
        }
    }
}

#[test]
fn an_option_an_accepted_decision_did_not_select_defines_nothing() {
    let unselected: [fn(&mut loftspec::model::decision::Decision); 3] = [
        |decision| decision.options[1].title = DEFINES_MB.to_owned(),
        |decision| decision.options[1].description = DEFINES_MB.to_owned(),
        |decision| decision.assessments[0].rationale = DEFINES_MB.to_owned(),
    ];
    for edit in unselected {
        let mut document = beside_binary("A page holds 5 MB.");
        edit(decision(&mut document));
        assert_eq!(named(&document), one(FEATURE, "MB"));
    }
}

#[test]
fn an_accepted_decision_defines_in_its_selected_option_and_its_outcome() {
    let in_force: [fn(&mut loftspec::model::decision::Decision); 4] = [
        |decision| decision.options[0].description = DEFINES_MB.to_owned(),
        |decision| decision.assessments[1].rationale = DEFINES_MB.to_owned(),
        |decision| decision.consequences[0].statement = DEFINES_MB.to_owned(),
        |decision| {
            decision.state = DecisionState::Accepted {
                selected_option: OptionId::new(key(23)),
                outcome: DEFINES_MB.to_owned(),
            };
        },
    ];
    for edit in in_force {
        let mut document = beside_binary("A page holds 5 MB.");
        edit(decision(&mut document));
        assert_eq!(byte_units(&document), Vec::<Finding>::new());
    }
}

#[test]
fn a_decision_that_is_not_accepted_defines_nothing() {
    let selected = OptionId::new(key(23));
    let states = [
        DecisionState::Proposed,
        DecisionState::Rejected {
            rationale: DEFINES_MB.to_owned(),
        },
        DecisionState::Retired {
            selected_option: selected,
            outcome: DEFINES_MB.to_owned(),
            rationale: "Over.".to_owned(),
        },
        superseded(0, 1),
    ];
    for state in states {
        let mut document = beside_binary("A page holds 5 MB.");
        set_state(&mut document, state);
        decision(&mut document).context = DEFINES_MB.to_owned();
        assert_eq!(named(&document), one(FEATURE, "MB"));
    }
}

#[test]
fn a_byte_unit_followed_by_ps_is_matched_as_that_unit() {
    let document = beside_binary("A link carries 50 MBps.");
    assert_eq!(named(&document), one(FEATURE, "MB"));
    let document = with_bodies("A page holds 5 MB.", "A link carries 64 MiBps.");
    assert_eq!(named(&document), one(FEATURE, "MB"));
    for written in ["50 Mbps", "50 MBpsx"] {
        let document = beside_binary(&format!("A link carries {written}."));
        assert!(byte_units(&document).is_empty(), "{written}");
    }
}

#[test]
fn a_quality_attribute_whose_unit_is_a_measure_per_byte_unit_states_a_quantity_in_it() {
    let document = with_units("Nothing measured.", "ms/MB", "MiB");
    assert_eq!(named(&document), one(10, "MB"));
}

#[test]
fn a_byte_unit_in_a_code_span_in_a_quality_attributes_unit_states_no_quantity() {
    let document = with_units("Nothing measured.", "`MB`/s", "MiB");
    assert_eq!(byte_units(&document), Vec::<Finding>::new());
}

#[test]
fn a_quality_attributes_unit_that_gives_a_count_of_bytes_defines_its_unit() {
    for body in ["Nothing measured.", "A page holds 5 MB."] {
        let document = with_units(body, "MB (10^6 bytes)", "MiB");
        assert_eq!(byte_units(&document), Vec::<Finding>::new(), "{body}");
    }
}
