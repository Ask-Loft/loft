//! The names of a declaration: the form each is held to, the unit that ends a measure's, and a
//! name declared twice.

use loftspec::base::monitoring::Unit;

use super::{example_with, one_of, read, refused};
use crate::common::text::DECLARATION;

const NAME: &str = "a name: a lowercase letter followed by at most 62 lowercase letters, digits \
                    and underscores";

const SOURCE: &str = "an event source's name: a lowercase letter or a digit followed by at most \
                      62 lowercase letters, digits, dots, underscores and hyphens";

/// What an error says a measure's name is, its units as the library lists them.
fn measure() -> String {
    let units: Vec<String> = Unit::NAMES.iter().map(|unit| format!("_{unit}")).collect();
    format!(
        "a measure's name: a lowercase letter followed by at most 62 lowercase letters, digits \
         and underscores that end in its unit, {}",
        one_of(&units)
    )
}

/// Each field of the example that gives a name, as the text before the name and the name, for
/// an event kind, a dimension and a monitoring binding, then for what a binding names.
const NAMED: [(&str, &str); 6] = [
    ("  - name: ", "http_request"),
    ("      - ", "route"),
    ("  - name: ", "slow_pages"),
    ("    event: ", "http_request"),
    ("      - dimension: ", "route"),
    ("      - dimension: ", "outcome"),
];

/// Each field of the example that names a measure: the declaration of one, and a binding's.
const MEASURED: [(&str, &str); 2] = [
    ("      - name: ", "duration_ms"),
    ("    measure: ", "duration_ms"),
];

/// Each field of the example that names an event source: the declaration of one, and an item of
/// a binding's `sources`.
const SENT_BY: [(&str, &str); 2] = [
    ("  - name: ", "shelf-server.eu_1"),
    ("      - ", "shelf-server.eu_1"),
];

/// The example with `written` in place of the name in `field`.
fn naming((before, name): (&str, &str), written: &str) -> String {
    example_with(
        &format!("{before}{name}\n"),
        &format!("{before}{written}\n"),
    )
}

/// A declaration whose one event kind holds `fields` beside its name.
fn holding(fields: &str) -> String {
    format!("{DECLARATION}{fields}")
}

/// Asserts that each of `names`, in place of the name in each of `fields`, is read.
#[track_caller]
fn accepts(fields: &[(&str, &str)], names: &[&str]) {
    for field in fields {
        for name in names {
            read(&naming(*field, name));
        }
    }
}

/// Asserts that each of `names`, in place of the name in each of `fields`, is an error where it
/// stands, saying that it is not `expected`.
#[track_caller]
fn refuses(fields: &[(&str, &str)], names: &[&str], expected: &str) {
    for field in fields {
        for name in names {
            let text = naming(*field, &format!("^\"{name}\""));
            refused(&text, &format!("`{name}` is not {expected}"));
        }
    }
}

#[test]
fn a_name_of_up_to_63_lowercase_letters_digits_and_underscores_is_accepted() {
    let longest = format!("{}_ms", "a".repeat(60));
    accepts(&NAMED, &["http_request", "a", "p95_of_2_", &longest]);
    accepts(&MEASURED, &["a_ms", "page_load_ms", "count_ms", &longest]);
}

#[test]
fn a_name_of_another_form_is_an_error_wherever_a_declaration_holds_one() {
    let long = format!("{}_ms", "a".repeat(61));
    let names = [
        "",
        long.as_str(),
        "5xx_ms",
        "_duration_ms",
        "Duration_ms",
        "duration_Ms",
        "duration-net_ms",
        "duration net_ms",
        "dur\u{e9}e_ms",
    ];
    refuses(&NAMED, &names, NAME);
    refuses(&MEASURED, &names, &measure());
}

#[test]
fn an_event_sources_name_of_up_to_63_characters_may_begin_with_a_digit_and_hold_dots_and_hyphens() {
    let longest = "a".repeat(63);
    let names = ["shelf-server.eu_1", "1st-server", "s", longest.as_str()];
    accepts(&SENT_BY, &names);
}

#[test]
fn an_event_sources_name_of_another_form_is_an_error_wherever_a_declaration_holds_one() {
    let long = "a".repeat(64);
    let names = [
        "",
        long.as_str(),
        ".shelf",
        "_shelf",
        "-shelf",
        "Shelf",
        "shelf server",
        "caf\u{e9}",
    ];
    refuses(&SENT_BY, &names, SOURCE);
}

#[test]
fn the_end_of_a_measures_name_gives_the_unit_of_its_values() {
    let units = [
        ("page_load_ms", Unit::Milliseconds),
        ("response_bytes", Unit::Bytes),
        ("price_cents", Unit::Cents),
        ("results_count", Unit::Count),
    ];
    for (name, unit) in units {
        let declaration = read(&naming(("      - name: ", "results_count"), name));
        assert_eq!(
            declaration.events[1].measures[0].name.unit(),
            unit,
            "{name}"
        );
    }
    assert_eq!(Unit::NAMES, ["ms", "bytes", "cents", "count"]);
}

#[test]
fn a_measures_name_that_ends_in_no_unit_is_an_error_that_lists_the_units() {
    let names = [
        "duration_seconds",
        "duration",
        "count",
        "discount",
        "duration_ms_",
        "ms_duration",
    ];
    refuses(&MEASURED, &names, &measure());
}

#[test]
fn a_name_declared_twice_is_an_error_at_the_second() {
    refused(
        &example_with("  - name: shelf-worker\n", "  - name: ^shelf-server.eu_1\n"),
        "`shelf-server.eu_1` stands twice among the event sources",
    );
    refused(
        &example_with("  - name: search\n", "  - name: ^http_request\n"),
        "`http_request` stands twice among the event kinds",
    );
    refused(
        &example_with("  - name: failed_searches\n", "  - name: ^slow_pages\n"),
        "`slow_pages` stands twice among the monitoring bindings",
    );
}

#[test]
fn a_name_that_an_event_kind_declares_twice_is_an_error_at_the_second() {
    let twice = |name: &str| {
        format!("`{name}` stands twice among the dimensions and measures of the event kind")
    };
    refused(
        &example_with("      - status\n", "      - ^route\n"),
        &twice("route"),
    );
    refused(
        &example_with(
            "      - name: response_bytes\n",
            "      - name: ^duration_ms\n",
        ),
        &twice("duration_ms"),
    );
    refused(
        &holding(
            "    dimensions:\n      - price_cents\n    measures:\n      - name: ^price_cents\n",
        ),
        &twice("price_cents"),
    );
    refused(
        &holding(
            "    measures:\n      - name: price_cents\n    dimensions:\n      - ^price_cents\n",
        ),
        &twice("price_cents"),
    );
}

#[test]
fn a_dimension_named_text_beside_a_free_text_is_an_error_at_the_second_of_the_two() {
    let both = "an event kind that holds `text: true` takes no dimension named `text`";
    refused(
        &holding("    dimensions:\n      - outcome\n      - text\n    ^text: true\n"),
        both,
    );
    refused(
        &holding("    text: true\n    dimensions:\n      - outcome\n      - ^\"text\"\n"),
        both,
    );
}

#[test]
fn a_dimension_named_text_is_read_in_an_event_kind_that_carries_no_free_text() {
    let apart = "    dimensions:\n      - text\n  - name: request_received\n    text: true\n";
    let events = read(&holding(apart)).events;
    assert_eq!(events[0].dimensions[0].as_str(), "text");
    assert_eq!([events[0].free_text, events[1].free_text], [false, true]);
}

#[test]
fn event_kinds_may_share_the_names_of_their_dimensions_and_measures() {
    let text = example_with(
        "      - outcome\n      - country\n",
        "      - status\n      - route\n",
    );
    let text = text.replacen("results_count", "duration_ms", 1);
    let events = read(&text).events;
    assert_eq!(events[0].measures[0], events[1].measures[0]);
    assert!(events[1].dimensions.contains(&events[0].dimensions[0]));
}

#[test]
fn an_event_source_an_event_kind_and_a_monitoring_binding_may_share_a_name() {
    let text = example_with("  - name: shelf-worker\n", "  - name: search\n");
    let declaration = read(&text.replacen("name: slow_pages", "name: search", 1));
    assert_eq!(declaration.sources[1].name.as_str(), "search");
    assert_eq!(declaration.events[1].name.as_str(), "search");
    assert_eq!(declaration.bindings[0].name.as_str(), "search");
}
