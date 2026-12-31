//! The declaration's own shape: its three lists, what each record holds, the fields it needs,
//! and the size of its file.

use loftspec::base::monitoring::{
    Declaration, DimensionName, EventKind, EventSource, Measure, Unit,
};
use loftspec::codec::{read_declaration, read_declaration_sited};

use super::{DECLARED, EXAMPLE, example_with, read, refused, sized};
use crate::common::merge::with;
use crate::common::text::DECLARATION;

const LIST: &str = "expected a list of at least one entry";
const RECORD: &str = "expected a mapping";
const ONE_LINE: &str = "expected a scalar on one line";
const FREE_TEXT: &str = "`true` without quotes; where the events carry no free text, leave \
                         `text` out";

fn names_of(kind: &EventKind) -> (Vec<&str>, Vec<(&str, Unit)>) {
    let dimensions = kind.dimensions.iter().map(DimensionName::as_str).collect();
    let measures = kind.measures.iter();
    let measures = measures.map(|measure| (measure.name.as_str(), measure.name.unit()));
    (dimensions, measures.collect())
}

#[test]
fn the_event_sources_and_the_event_kinds_are_read_in_the_order_written() {
    let Declaration {
        sources, events, ..
    } = read(EXAMPLE);
    let sources: Vec<&str> = sources.iter().map(|source| source.name.as_str()).collect();
    assert_eq!(sources, ["shelf-server.eu_1", "shelf-worker"]);
    let kinds: Vec<&str> = events.iter().map(|kind| kind.name.as_str()).collect();
    assert_eq!(kinds, ["http_request", "search", "worker_started"]);
    let request = (
        vec!["route", "status"],
        vec![
            ("duration_ms", Unit::Milliseconds),
            ("response_bytes", Unit::Bytes),
        ],
    );
    assert_eq!(names_of(&events[0]), request);
    let search = (
        vec!["outcome", "country"],
        vec![("results_count", Unit::Count)],
    );
    assert_eq!(names_of(&events[1]), search);
}

#[test]
fn a_declaration_read_with_the_places_of_its_parts_is_the_one_read_alone() {
    let sited = read_declaration_sited(EXAMPLE.as_bytes()).unwrap();
    assert_eq!(*sited.declaration(), read(EXAMPLE));
}

#[test]
fn the_fields_of_each_record_are_those_the_format_defines() {
    assert_eq!(Declaration::FIELDS, ["sources", "events", "bindings"]);
    assert_eq!(EventSource::FIELDS, ["name"]);
    assert_eq!(
        EventKind::FIELDS,
        ["name", "dimensions", "measures", "text"]
    );
    assert_eq!(Measure::FIELDS, ["name"]);
}

#[test]
fn a_declaration_without_bindings_is_read_with_none() {
    assert_eq!(read(DECLARED).bindings, []);
    assert_eq!(read(EXAMPLE).bindings.len(), 3);
}

#[test]
fn an_event_kind_without_dimensions_or_without_measures_is_read_with_none() {
    let with = |rest: &str| read(&format!("{DECLARATION}{rest}")).events.remove(0);
    let measures = with("    measures:\n      - name: duration_ms\n");
    assert_eq!(measures.dimensions, []);
    assert_eq!(measures.measures.len(), 1);
    let dimensions = with("    dimensions:\n      - outcome\n");
    assert_eq!(dimensions.dimensions.len(), 1);
    assert_eq!(dimensions.measures, []);
    let neither = with("");
    assert_eq!((neither.dimensions, neither.measures), (vec![], vec![]));
}

#[test]
fn the_events_of_a_kind_may_carry_a_free_text_only_where_it_holds_text_true() {
    let free_text = |text: &str| -> Vec<bool> {
        let events = read(text).events;
        events.iter().map(|kind| kind.free_text).collect()
    };
    assert_eq!(free_text(EXAMPLE), [false, true, false]);
    let without = example_with("    text: true\n", "");
    assert_eq!(free_text(&without), [false, false, false]);
}

#[test]
fn a_text_that_is_anything_but_a_plain_true_is_an_error() {
    let holding = |value: &str| example_with("    text: true\n", &format!("    text:{value}\n"));
    for value in [
        "false", "yes", "on", "1", "True", "TRUE", "true,", "\"true\"", "\"\"",
    ] {
        let written = value.trim_matches('"');
        let message = format!("`{written}` is not {FREE_TEXT}");
        refused(&holding(&format!(" ^{value}")), &message);
    }
    for other in [
        "^",
        " ^|-\n      true",
        "\n      ^- true",
        "\n      ^of: true",
    ] {
        refused(&holding(other), &format!("expected {FREE_TEXT}"));
    }
    // One that is refused allows no free text, so a dimension named `text` is no fault beside it.
    refused(
        &format!("{DECLARATION}    dimensions:\n      - text\n    text: ^false\n"),
        &format!("`false` is not {FREE_TEXT}"),
    );
}

#[test]
fn a_construct_outside_the_yaml_subset_is_an_error_where_it_stands() {
    refused(&format!("^# Who sends events.\n{DECLARED}"), "a comment");
    refused("sources: ^[api]\n", "a flow collection");
    refused("sources:\n  - name: ^'api'\n", "a single-quoted scalar");
    refused(
        &example_with("          - 4xx\n", "          - ^\t4xx\n"),
        "a tab where a space separates",
    );
    refused(
        &format!("{DECLARED}^events:\n  - name: search\n"),
        "the field `events` is repeated",
    );
}

#[test]
fn bytes_that_are_not_utf_8_are_an_error_at_their_offset() {
    let error = read_declaration(b"sources:\n  - name: \xff\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "spec/berth.yaml:byte 19: the bytes are not UTF-8"
    );
}

#[test]
fn a_field_the_format_does_not_define_is_an_error_in_every_record_of_the_declaration() {
    let undefined = |name: &str| format!("the field `{name}` is not one the Format defines here");
    refused(&format!("{DECLARED}^owner: shelf\n"), &undefined("owner"));
    refused(
        &example_with(
            "  - name: shelf-worker\n",
            "  - name: shelf-worker\n    ^host: a\n",
        ),
        &undefined("host"),
    );
    refused(
        &example_with(
            "  - name: worker_started\n",
            "  - name: worker_started\n    ^sources:\n      - shelf-worker\n",
        ),
        &undefined("sources"),
    );
    refused(
        &example_with(
            "      - name: duration_ms\n",
            "      - name: duration_ms\n        ^unit: ms\n",
        ),
        &undefined("unit"),
    );
}

#[test]
fn a_declaration_without_sources_or_without_events_is_an_error() {
    refused(
        "^events:\n  - name: search\n",
        "the field `sources` is required",
    );
    refused(
        "^sources:\n  - name: api\n",
        "the field `events` is required",
    );
}

#[test]
fn an_empty_file_is_an_error_at_its_start() {
    for text in ["^", "^\n\n"] {
        refused(text, "expected a monitoring declaration; the file is empty");
    }
}

#[test]
fn an_event_source_an_event_kind_and_a_measure_without_a_name_are_errors() {
    refused(
        &example_with("  - name: search\n    dimensions:", "  - ^dimensions:"),
        "the field `name` is required",
    );
    // An event source and a measure have no other field, so one without a name is blank or
    // holds a field the Format does not define.
    let undefined = "the field `label` is not one the Format defines here";
    for (named, start) in [
        ("  - name: shelf-worker\n", "  -"),
        ("      - name: results_count\n", "      -"),
    ] {
        let blank = example_with(named, &format!("{start}^\n"));
        refused(&blank, RECORD);
        let other = example_with(named, &format!("{start} ^label: a\n"));
        refused(&other, undefined);
    }
}

#[test]
fn a_list_written_with_no_entry_is_an_error_wherever_the_format_defines_a_list() {
    refused("sources:^\nevents:\n  - name: search\n", LIST);
    refused("sources:\n  - name: api\nevents:^\n", LIST);
    refused(&format!("{DECLARED}bindings:^\n"), LIST);
    refused(
        &example_with(
            "    dimensions:\n      - route\n      - status\n",
            "    dimensions:^\n",
        ),
        LIST,
    );
    refused(
        &example_with(
            "    measures:\n      - name: results_count\n",
            "    measures:^\n",
        ),
        LIST,
    );
    refused(
        &example_with(
            "    sources:\n      - shelf-server.eu_1\n",
            "    sources:^\n",
        ),
        LIST,
    );
    refused(
        &example_with(
            "    counts:\n      - dimension: outcome\n        is:\n          - failed\n          - timeout\n",
            "    counts:^\n",
        ),
        LIST,
    );
    refused(
        &example_with(
            "    reads:\n      - dimension: country\n        not:\n          - \"\"\n",
            "    reads:^\n",
        ),
        LIST,
    );
    refused(
        &example_with("        not:\n          - \"\"\n", "        not:^\n"),
        LIST,
    );
    refused(
        &example_with(
            "        is:\n          - failed\n          - timeout\n",
            "        is:^\n",
        ),
        LIST,
    );
}

#[test]
fn a_scalar_where_the_format_defines_a_list_is_an_error() {
    refused("sources: ^api\nevents:\n  - name: search\n", LIST);
    refused("sources:\n  - name: api\nevents: ^search\n", LIST);
    refused(&format!("{DECLARED}bindings: ^none\n"), LIST);
}

#[test]
fn a_scalar_where_the_format_defines_a_record_is_an_error() {
    refused("^declaration\n", "`declaration` is not a field name");
    refused("sources:\n  - ^api\nevents:\n  - name: search\n", RECORD);
    refused(
        &example_with("      - name: results_count\n", "      - ^results_count\n"),
        RECORD,
    );
}

#[test]
fn a_record_where_the_format_defines_a_list_is_an_error() {
    // As where the dash of a list's one entry is left out.
    refused("sources:\n  ^name: api\nevents:\n  - name: search\n", LIST);
    refused("sources:\n  - name: api\nevents:\n  ^name: search\n", LIST);
    refused(
        &example_with(
            "      - name: results_count\n",
            "      ^name: results_count\n",
        ),
        LIST,
    );
    refused(
        &example_with(
            "      - dimension: country\n",
            "        ^dimension: country\n",
        ),
        LIST,
    );
}

#[test]
fn a_list_where_the_format_defines_a_record_is_an_error() {
    refused("^- sources\n", RECORD);
    refused(
        "sources:\n  -\n    ^- name: api\nevents:\n  - name: search\n",
        RECORD,
    );
    refused(
        &example_with(
            "      - name: results_count\n",
            "      -\n        ^- name: results_count\n",
        ),
        RECORD,
    );
}

#[test]
fn a_list_or_a_record_where_the_format_defines_a_scalar_is_an_error() {
    refused(
        "sources:\n  - name:\n      ^- api\nevents:\n  - name: search\n",
        ONE_LINE,
    );
    refused(
        &example_with("      - outcome\n", "      - ^name: outcome\n"),
        ONE_LINE,
    );
    refused(
        &example_with("    window: 6h\n", "    window:\n      ^hours: 6\n"),
        ONE_LINE,
    );
    refused(
        &example_with(
            "    minimumSample: 200\n",
            "    minimumSample:\n      ^- 200\n",
        ),
        ONE_LINE,
    );
    refused(
        &example_with("    threshold: 500\n", "    threshold:^\n"),
        ONE_LINE,
    );
    refused(
        "sources:\n  - name:^\nevents:\n  - name: search\n",
        ONE_LINE,
    );
}

#[test]
fn a_scalar_written_as_a_literal_block_is_an_error_at_the_block() {
    let failed = "          - failed\n          - timeout\n";
    for (written, block) in [
        ("  - name: search\n", "  - name: ^|-\n      search\n"),
        ("      - route\n", "      - ^|-\n        route\n"),
        ("    threshold: 500\n", "    threshold: ^|-\n      500\n"),
        ("          - 503\n", "          - ^|\n            503\n"),
        ("          - 503\n", "          - ^|\n"),
        // The block is the fault that is told, not that its text stands twice.
        (
            failed,
            "          - ^|\n            a\n          - |\n            a\n",
        ),
    ] {
        refused(&example_with(written, block), ONE_LINE);
    }
}

#[test]
fn a_misspelled_field_is_the_error_reported_rather_than_the_field_it_leaves_out() {
    refused(
        &example_with("    window: 6h\n", "    ^windw: 6h\n"),
        "the field `windw` is not one the Format defines here",
    );
}

#[test]
fn of_two_faults_the_one_that_comes_first_in_the_file_is_reported() {
    let undefined = |name: &str| format!("the field `{name}` is not one the Format defines here");
    // Above a name that the file declares twice further down.
    let twice = example_with("  - name: page_latency\n", "  - name: slow_pages\n");
    refused(
        &with(
            &twice,
            &[(
                "  - name: worker_started\n",
                "  - name: worker_started\n    ^owner: a\n",
            )],
        ),
        &undefined("owner"),
    );
    // The lists stand in the order that the author gave them.
    refused(
        "events:\n  - ^kind: search\nsources:\n  - host: api\n",
        &undefined("kind"),
    );
    // So do the fields of a record.
    let binding = "bindings:\n  - window: ^|\n      6h\n    event: Search\n    name: Slow\n";
    let entry = "bindings:\n  - reads:\n      - is:\n          - ^|\n            a\n        dimension: Route\n";
    for lists in [binding, entry] {
        refused(&format!("{DECLARED}{lists}"), ONE_LINE);
    }
    refused(
        "sources:\n  - name: api\nevents:\n  - dimensions:\n      - ^|\n        route\n    name: Search\n",
        ONE_LINE,
    );
    refused(
        "sources:\n  - name: api\nevents:\n  - text: ^false\n    name: Search\n",
        &format!("`false` is not {FREE_TEXT}"),
    );
    // An entry holds one of `is` and `not`, and both are read where it holds both.
    for lists in [
        "        is:\n          - ^|\n            a\n        not:\n          - b\n",
        "        is:\n          - a\n        not:\n          - ^|\n            b\n",
    ] {
        let entry = format!("bindings:\n  - reads:\n      - dimension: route\n{lists}");
        refused(&format!("{DECLARED}{entry}"), ONE_LINE);
    }
    // What a record lacks shows once it is read to its end.
    refused(
        "sources:\n  - ^host: api\n    port: 1\n",
        &undefined("host"),
    );
    let incomplete = example_with("    threshold: 500\n", "");
    refused(
        &with(&incomplete, &[("          - 4xx\n", "          - ^|\n")]),
        ONE_LINE,
    );
    refused(
        &with(
            &incomplete,
            &[
                ("  - name: slow_pages\n", "  - ^name: slow_pages\n"),
                ("    window: 24h\n", "    window: 5h\n"),
            ],
        ),
        "the reading `share_over` needs `threshold`",
    );
    // Of two records that end together, the inner one ends first.
    refused(
        &format!("{DECLARED}bindings:\n  - name: slow\n    reads:\n      - ^dimension: route\n"),
        "an entry holds neither `is` nor `not`",
    );
}

#[test]
fn a_declaration_of_262144_bytes_is_read_and_a_longer_one_is_an_error_that_states_the_limit() {
    assert_eq!(read(&sized(262_144)), read(EXAMPLE));
    let error = read_declaration(sized(262_145).as_bytes()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "spec/berth.yaml: the file holds 262145 bytes; a monitoring declaration holds at most \
         262144"
    );
}
