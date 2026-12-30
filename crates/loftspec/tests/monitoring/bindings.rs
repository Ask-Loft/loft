//! A monitoring binding: what each of its fields is read as, the fields each reading needs and
//! those it does not take, and each value the Format does not define for a field.

use loftspec::base::content::attributes::QualityAggregation;
use loftspec::base::monitoring::{MonitoringBinding, Reading, ReadingName, SourceName, Window};
use loftspec::ids::QualityAttributeId;

use super::{DECLARED, EXAMPLE, example_with, one_of, read, refused};
use crate::common::key;

/// The least a monitoring binding holds beside its reading and what that reading needs.
const BINDING: &str = "\
bindings:
  - name: page_latency
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: search
    window: 6h
";

/// A declaration whose one binding holds `fields` beside [`BINDING`]'s.
fn bound(fields: &str) -> String {
    format!("{DECLARED}{BINDING}{fields}")
}

fn reading(fields: &str) -> Reading {
    read(&bound(fields)).bindings.remove(0).reading
}

const COUNTS: &str = "    counts:\n      - dimension: outcome\n        is:\n          - failed\n";
const MEASURE: &str = "    measure: duration_ms\n";
const THRESHOLD: &str = "    threshold: 500\n";

#[test]
fn a_monitoring_binding_reads_each_of_its_fields() {
    assert_eq!(
        MonitoringBinding::FIELDS,
        [
            "name",
            "qualityAttribute",
            "event",
            "reading",
            "measure",
            "threshold",
            "window",
            "minimumSample",
            "sources",
            "reads",
            "counts",
        ]
    );
    let binding = read(EXAMPLE).bindings.remove(0);
    assert_eq!(binding.name.as_str(), "slow_pages");
    assert_eq!(binding.quality_attribute, QualityAttributeId::new(key(8)));
    assert_eq!(binding.event.as_str(), "http_request");
    let Reading::ShareOver {
        measure, threshold, ..
    } = &binding.reading
    else {
        panic!("{binding:?}");
    };
    assert_eq!((measure.as_str(), *threshold), ("duration_ms", 500));
    assert_eq!(binding.window, Window::One);
    assert_eq!(binding.minimum_sample, Some(200));
    let sources: Vec<&str> = binding.sources.iter().map(SourceName::as_str).collect();
    assert_eq!(sources, ["shelf-server.eu_1"]);
    assert_eq!(binding.reads.len(), 2);
}

#[test]
fn a_monitoring_binding_leaves_out_what_it_does_not_need() {
    let binding = read(EXAMPLE).bindings.remove(2);
    assert_eq!(binding.minimum_sample, None);
    assert_eq!(binding.sources, []);
    assert_eq!(binding.reads, []);
}

#[test]
fn a_reading_that_combines_a_measures_values_reads_as_the_aggregation_of_its_name() {
    let names = [
        "p95", "p99", "median", "mean", "maximum", "minimum", "total",
    ];
    for name in names {
        let read = reading(&format!("    reading: {name}\n{MEASURE}"));
        let Reading::Combined {
            measure,
            aggregation,
            ..
        } = &read
        else {
            panic!("{read:?}");
        };
        assert_eq!(measure.as_str(), "duration_ms");
        assert_eq!(aggregation.as_str(), name);
    }
    assert_eq!(ReadingName::NAMES[..7], names);
    assert_eq!(ReadingName::NAMES[7..], ["share", "share_over"]);
}

#[test]
fn a_share_reads_what_it_counts_and_a_share_over_its_measure_and_threshold() {
    let share = reading(&format!("    reading: share\n{COUNTS}"));
    let Reading::Share { counts, .. } = share else {
        panic!("{share:?}");
    };
    assert_eq!(counts.len(), 1);
    assert_eq!(counts[0].dimension.as_str(), "outcome");
    let over = reading(&format!("    reading: share_over\n{MEASURE}{THRESHOLD}"));
    let Reading::ShareOver {
        measure, threshold, ..
    } = over
    else {
        panic!("{over:?}");
    };
    assert_eq!((measure.as_str(), threshold), ("duration_ms", 500));
}

/// `text`, whose one binding is [`BINDING`]'s, marked where that binding begins.
fn marked(text: &str) -> String {
    text.replacen("  - name: page_latency\n", "  - ^name: page_latency\n", 1)
}

/// The fields that `reading` needs of those that only some readings take.
fn needed(reading: ReadingName) -> &'static [&'static str] {
    match reading {
        ReadingName::Share => &["counts"],
        ReadingName::ShareOver => &["measure", "threshold"],
        ReadingName::P95
        | ReadingName::P99
        | ReadingName::Median
        | ReadingName::Mean
        | ReadingName::Maximum
        | ReadingName::Minimum
        | ReadingName::Total => &["measure"],
        added => panic!("say here what `{}` needs", added.as_str()),
    }
}

#[test]
fn a_reading_without_a_field_it_needs_or_with_one_it_does_not_take_is_an_error_that_names_both() {
    let written = [
        ("measure", MEASURE),
        ("threshold", THRESHOLD),
        ("counts", COUNTS),
    ];
    for reading in ReadingName::ALL {
        let name = reading.as_str();
        let needs = |field: &str| needed(*reading).contains(&field);
        let with = |holds: &dyn Fn(&str) -> bool| {
            let fields = written.iter().filter(|(field, _)| holds(field));
            let fields: String = fields.map(|(_, lines)| *lines).collect();
            bound(&format!("    reading: {name}\n{fields}"))
        };
        read(&with(&needs));
        for (field, lines) in written {
            if needs(field) {
                let without = with(&|other| needs(other) && other != field);
                let message = format!("the reading `{name}` needs `{field}`");
                refused(&marked(&without), &message);
            } else {
                let extra = format!("{}    ^{}", with(&needs), lines.trim_start());
                refused(&extra, &format!("the reading `{name}` takes no `{field}`"));
            }
        }
        assert_eq!(reading.fields(), needed(*reading), "{name}");
    }
}

#[test]
fn a_monitoring_binding_without_a_field_that_each_needs_is_an_error() {
    let whole = bound(&format!("    reading: p95\n{MEASURE}"));
    read(&whole);
    for (field, line) in [
        (
            "qualityAttribute",
            "    qualityAttribute: 00000000-0000-7000-8000-000000000008\n",
        ),
        ("event", "    event: search\n"),
        ("reading", "    reading: p95\n"),
        ("window", "    window: 6h\n"),
    ] {
        let without = marked(&whole).replacen(line, "", 1);
        refused(&without, &format!("the field `{field}` is required"));
    }
    let nameless = whole.replacen("name: page_latency\n    quality", "^quality", 1);
    refused(&nameless, "the field `name` is required");
}

#[test]
fn a_field_the_format_does_not_define_in_a_monitoring_binding_is_an_error() {
    refused(
        &bound(&format!("    ^unit: ms\n    reading: p95\n{MEASURE}")),
        "the field `unit` is not one the Format defines here",
    );
}

#[test]
fn a_quality_attribute_that_is_not_a_key_is_an_error() {
    let key = "qualityAttribute: 00000000-0000-7000-8000-000000000008";
    for value in ["QA-12", "", "00000000-0000-7000-8000-00000000000A"] {
        refused(
            &example_with(key, &format!("qualityAttribute: ^\"{value}\"")),
            &format!(
                "`{value}` is not the key of a Quality Attribute, a lowercase hyphenated UUID"
            ),
        );
    }
}

#[test]
fn a_reading_the_format_does_not_define_is_an_error_that_lists_those_it_does() {
    let expected = format!("a reading: {}", one_of(ReadingName::NAMES));
    // A Quality Attribute's target may take `each` and `single`, which combine no values.
    for value in ["p50", "each", "single", "P95", ""] {
        refused(
            &bound(&format!("    reading: ^\"{value}\"\n{MEASURE}")),
            &format!("`{value}` is not {expected}"),
        );
        assert_eq!(ReadingName::parse(value), None);
    }
    assert!(QualityAggregation::parse("each").is_some());
}

#[test]
fn each_of_the_eight_windows_is_accepted_and_no_other_length_or_spelling_is() {
    let window = |written: &str| {
        let fields = format!("    reading: p95\n{MEASURE}");
        bound(&fields).replacen("window: 6h", &format!("window: {written}"), 1)
    };
    let eight = ["1h", "2h", "3h", "4h", "6h", "8h", "12h", "24h"];
    assert_eq!(Window::NAMES, eight);
    for name in eight {
        let binding = read(&window(name)).bindings.remove(0);
        assert_eq!(binding.window.as_str(), name);
    }
    let expected = format!("a window: {}", one_of(&eight));
    for other in ["5h", "48h", "0h", "06h", "360m", "6H", "6 h", "1d", "6", ""] {
        refused(
            &window(&format!("^\"{other}\"")),
            &format!("`{other}` is not {expected}"),
        );
    }
}

/// Asserts that `field` takes each of `numbers`, and refuses each of `others`, which it writes
/// as they are, as anything but a whole number from `least`.
#[track_caller]
fn numbers(field: &str, least: &str, numbers: &[&str], others: &[&str]) {
    let old = if field == "threshold" { "500" } else { "200" };
    let line = |number: &str| format!("{field}: {number}\n");
    let written = |number: &str| example_with(&line(old), &line(number));
    for number in numbers {
        let binding = read(&written(number)).bindings.remove(0);
        let read = match &binding.reading {
            Reading::ShareOver { threshold, .. } if field == "threshold" => threshold.to_string(),
            _ => binding.minimum_sample.unwrap().to_string(),
        };
        assert_eq!(&read, number, "{field}");
    }
    for other in others {
        let value = other.trim_matches('"');
        refused(
            &written(&format!("^{other}")),
            &format!(
                "`{value}` is not a whole number from {least} to 9007199254740991 in its shortest \
                 form, without quotes"
            ),
        );
    }
}

#[test]
fn a_threshold_is_a_whole_number_that_canonical_json_writes_exactly_in_its_shortest_form() {
    numbers(
        "threshold",
        "-9007199254740991",
        &["0", "-1", "500", "9007199254740991", "-9007199254740991"],
        &[
            "9007199254740992",
            "-9007199254740992",
            "99999999999999999999",
            "0500",
            "+500",
            "-0",
            "500.0",
            "5e2",
            "0x1f",
            "1_000",
            "\"500\"",
            "\"\"",
            "half",
        ],
    );
}

#[test]
fn a_minimum_sample_is_a_whole_number_from_1_in_its_shortest_form() {
    numbers(
        "minimumSample",
        "1",
        &["1", "200", "9007199254740991"],
        &[
            "0",
            "-1",
            "9007199254740992",
            "0200",
            "+200",
            "-0",
            "200.0",
            "\"200\"",
        ],
    );
}

#[test]
fn an_event_source_listed_twice_in_a_monitoring_binding_is_an_error_at_the_second() {
    refused(
        &example_with(
            "      - shelf-server.eu_1\n",
            "      - shelf-server.eu_1\n      - shelf-worker\n      - ^\"shelf-server.eu_1\"\n",
        ),
        "`shelf-server.eu_1` stands twice among the event sources of the monitoring binding",
    );
}

#[test]
fn two_monitoring_bindings_may_read_one_quality_attribute() {
    let bindings = read(EXAMPLE).bindings;
    assert_eq!(bindings[0].quality_attribute, bindings[2].quality_attribute);
    assert_ne!(bindings[0].quality_attribute, bindings[1].quality_attribute);
}

#[test]
fn a_monitoring_binding_is_read_without_looking_up_what_it_names() {
    for (from, to) in [
        ("    event: http_request\n", "    event: http_response\n"),
        ("    measure: duration_ms\n", "    measure: wait_ms\n"),
        ("      - dimension: route\n", "      - dimension: path\n"),
        // `search` holds `text: true`, so it can declare no dimension of this name.
        ("      - dimension: country\n", "      - dimension: text\n"),
        ("      - dimension: outcome\n", "      - dimension: text\n"),
        (
            "    sources:\n      - shelf-server.eu_1\n",
            "    sources:\n      - shelf-client\n",
        ),
        ("    sources:\n      - shelf-server.eu_1\n", ""),
        // The key of no node, whatever document it is read beside.
        (
            "00000000-0000-7000-8000-000000000008",
            "00000000-0000-7000-8000-0000000fffff",
        ),
    ] {
        assert_eq!(read(&example_with(from, to)).bindings.len(), 3, "{to}");
    }
}
