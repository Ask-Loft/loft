//! The format reference's section on `spec/berth.yaml` against the reader of that file: each
//! record's fields in order, marked as the reader takes them; each reading with the fields it
//! takes, each window and each unit; the readings each aggregation takes and the units that agree
//! with each number; and a declaration the reader accepts.

use std::collections::BTreeMap;

use loftspec::base::content::attributes::{BandKind, QualityAggregation};
use loftspec::base::monitoring::{
    Choice, Declaration, EventKind, EventSource, Measure, MonitoringBinding, Reading, ReadingName,
    Unit, Window,
};
use loftspec::base::yaml::{self, Out};
use loftspec::codec::read_declaration;

use super::examples;
use super::format::format;
use crate::common::skill::markdown::{field_tables, section, spans, table};

const DECLARATION: &str = "Monitoring declaration";
const SOURCE: &str = "Event source";
const EVENT: &str = "Event kind";
const MEASURE: &str = "Measure";
const BINDING: &str = "Monitoring binding";
const ENTRY: &str = "`reads` and `counts` entry";

/// The records the section's field tables describe, each with its fields.
pub const TABLES: [(&str, &[&str]); 6] = [
    (DECLARATION, Declaration::FIELDS),
    (SOURCE, EventSource::FIELDS),
    (EVENT, EventKind::FIELDS),
    (MEASURE, Measure::FIELDS),
    (BINDING, MonitoringBinding::FIELDS),
    (ENTRY, Choice::FIELDS),
];

/// A record and one of its fields.
type Lacking<'a> = (&'a str, &'a str);

/// The record `name` of `fields`, without the field that `lacking` names.
fn record(name: &str, mut fields: Vec<(&'static str, Out)>, lacking: Lacking) -> Out {
    fields.retain(|(field, _)| (name, *field) != lacking);
    if fields.is_empty() {
        // The writer leaves an empty mapping to its caller; as a list's entry it is a blank one.
        return Out::Plain(String::new());
    }
    Out::Mapping(fields)
}

/// A declaration that holds every field `reading` takes, with an entry that lists its values
/// under `side`, without the field that `lacking` names.
fn declared(reading: ReadingName, side: &'static str, lacking: Lacking) -> String {
    let record = |name, fields| record(name, fields, lacking);
    let token = |text: &str| Out::Token(text.to_owned());
    let list = |entry| Out::Sequence(vec![entry]);
    let source = record(SOURCE, vec![("name", token("shelf"))]);
    let measure = record(MEASURE, vec![("name", token("duration_ms"))]);
    let event = vec![
        ("name", token("search")),
        ("dimensions", list(token("outcome"))),
        ("measures", list(measure)),
        ("text", Out::Plain("true".to_owned())),
    ];
    let entry = vec![
        ("dimension", token("outcome")),
        (side, list(token("failed"))),
    ];
    let chosen = list(record(ENTRY, entry));
    let mut binding = vec![
        ("name", token("failed_searches")),
        (
            "qualityAttribute",
            token("00000000-0000-7000-8000-000000000001"),
        ),
        ("event", token("search")),
        ("reading", token(reading.as_str())),
        ("window", token("1h")),
        ("minimumSample", Out::Integer(1)),
        ("sources", list(token("shelf"))),
        ("reads", chosen.clone()),
    ];
    binding.extend(reading.fields().iter().map(|field| match *field {
        "measure" => (*field, token("duration_ms")),
        "threshold" => (*field, Out::Integer(500)),
        "counts" => (*field, chosen.clone()),
        other => panic!("no value is given for `{other}`"),
    }));
    let declaration = vec![
        ("sources", list(source)),
        ("events", list(record(EVENT, event))),
        ("bindings", list(record(BINDING, binding))),
    ];
    yaml::write(&record(DECLARATION, declaration))
}

/// Of the declarations with each reading and each side of an entry, those the reader accepts
/// without the field that `lacking` names.
fn accepted(lacking: Lacking) -> usize {
    let texts = ReadingName::ALL
        .iter()
        .flat_map(|reading| ["is", "not"].map(|side| declared(*reading, side, lacking)));
    texts
        .filter(|text| read_declaration(text.as_bytes()).is_ok())
        .count()
}

#[test]
fn each_field_of_the_declaration_is_named_in_order_and_marked_as_its_reader_takes_it() {
    assert_eq!(
        accepted(("", "")),
        2 * ReadingName::ALL.len(),
        "each whole declaration reads"
    );
    let tables = field_tables(&format());
    for (record, fields) in TABLES {
        let described = &tables[record];
        let names: Vec<&str> = described.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, fields, "{record}");
        for (name, mark) in described {
            // A field that some declaration may lack is optional.
            let word = if accepted((record, name)) > 0 {
                "optional"
            } else {
                "required"
            };
            assert!(
                mark.starts_with(word),
                "{record} `{name}` is {word}: {mark}"
            );
        }
    }
}

#[test]
fn each_reading_is_listed_with_the_fields_it_takes() {
    let markdown = format();
    let table = table(section(&markdown, DECLARATION), "`reading`");
    let mut listed = BTreeMap::new();
    for row in &table.rows {
        for reading in spans(&row[0]) {
            assert_eq!(
                listed.insert(reading, spans(&row[1])),
                None,
                "{reading} twice"
            );
        }
    }
    let readings = ReadingName::ALL.iter();
    let taken = readings.map(|reading| (reading.as_str(), reading.fields().to_vec()));
    assert_eq!(listed, taken.collect());
}

/// The kinds of band that a cell of the table of aggregations names; every one where it says
/// `any`.
fn bands(cell: &str) -> Vec<BandKind> {
    if cell == "any" {
        return BandKind::ALL.to_vec();
    }
    let named = spans(cell).into_iter().map(BandKind::parse);
    named.collect::<Option<_>>().expect("each names a kind")
}

#[test]
fn each_aggregation_is_listed_with_the_readings_it_takes_under_each_kind_of_band() {
    let markdown = format();
    let table = table(section(&markdown, DECLARATION), "`aggregation`");
    let mut listed = BTreeMap::new();
    for row in &table.rows {
        let readings = spans(&row[2]);
        for aggregation in spans(&row[0]) {
            // A row that lists no reading says that its aggregations take that of their name.
            let own = readings.is_empty() && aggregation != "single";
            let taken = if own {
                vec![aggregation]
            } else {
                readings.clone()
            };
            for band in bands(&row[1]) {
                let place = (aggregation, band.as_str());
                let twice = listed.insert(place, taken.clone());
                assert_eq!(twice, None, "{place:?} twice");
            }
        }
    }
    let expected = QualityAggregation::ALL.iter().flat_map(|aggregation| {
        BandKind::ALL.iter().map(|band| {
            let taken = ReadingName::taken_by(*aggregation, *band).iter();
            let taken = taken.map(|reading| reading.as_str()).collect();
            ((aggregation.as_str(), band.as_str()), taken)
        })
    });
    assert_eq!(listed, expected.collect());
}

/// How a measure's name ends, once for each unit, such as `_ms`.
fn ends_of_measures() -> Vec<String> {
    Unit::NAMES.iter().map(|unit| format!("_{unit}")).collect()
}

/// Whether a target in `unit` agrees with what `giver` gives: a measure whose name ends in it, or
/// a reading by its name.
fn agrees(giver: &str, unit: &str) -> bool {
    if let Some(measure) = giver.strip_prefix('_') {
        return Unit::parse(measure).expect(giver).agrees_with(unit);
    }
    let text = declared(ReadingName::parse(giver).expect(giver), "is", ("", ""));
    let declaration = read_declaration(text.as_bytes()).unwrap();
    declaration.bindings[0].reading.agrees_with(unit)
}

#[test]
fn each_number_is_listed_with_the_units_of_a_target_that_agree_with_it() {
    let markdown = format();
    let table = table(section(&markdown, DECLARATION), "Number");
    let row = |giver: &str| {
        let mut rows = table.rows.iter();
        let row = rows.find(|row| spans(&row[0]).contains(&giver));
        spans(&row.unwrap_or_else(|| panic!("no row for {giver}"))[1])
    };
    let measures = ends_of_measures();
    let listed: Vec<&str> = table.rows.iter().flat_map(|row| spans(&row[1])).collect();
    for giver in measures
        .iter()
        .map(String::as_str)
        .chain(["share", "share_over"])
    {
        // A number of things has no list: the row names one unit that agrees and one that does not.
        let units = match giver {
            "_count" => vec!["rows"],
            _ => row(giver),
        };
        assert!(
            units.iter().all(|unit| row(giver).contains(unit)),
            "{giver}"
        );
        for unit in &listed {
            assert_eq!(
                agrees(giver, unit),
                units.contains(unit),
                "{giver} and `{unit}`"
            );
        }
    }
    assert_eq!(table.rows.len(), Unit::NAMES.len() + 1);
    // The units above are those the table lists, so one it leaves out shows only here.
    for measure in Unit::ALL.iter().filter(|unit| **unit != Unit::Count) {
        let end = format!("_{}", measure.as_str());
        assert_eq!(row(&end), measure.target_units(), "{end}");
    }
}

/// What the row of `field` in the field table of `record` lists as code.
fn listed(record: &str, field: &str) -> Vec<String> {
    let tables = field_tables(&format());
    let (_, mark) = (tables[record].iter())
        .find(|(name, _)| name == field)
        .unwrap_or_else(|| panic!("{record} has no `{field}`"));
    spans(mark).into_iter().map(str::to_owned).collect()
}

#[test]
fn each_window_and_each_unit_of_the_format_is_listed_and_no_other() {
    assert_eq!(listed(BINDING, "window"), Window::NAMES);
    assert_eq!(listed(MEASURE, "name"), ends_of_measures());
}

#[test]
fn true_is_listed_as_the_one_value_of_an_event_kinds_text() {
    assert_eq!(listed(EVENT, "text"), ["true"]);
}

#[test]
fn the_declaration_shown_is_read_and_its_binding_names_what_the_example_holds() {
    let tree = examples(&format()).tree;
    let text = |path: &str| &tree.iter().find(|(file, _)| file == path).unwrap().1;
    let declaration = read_declaration(text("spec/berth.yaml").as_bytes()).unwrap();
    let [binding] = &declaration.bindings[..] else {
        panic!("one binding is shown: {declaration:?}");
    };
    assert_eq!(binding.sources, [], "the binding names no source");
    assert_eq!(declaration.sources.len(), 1, "so one source is declared");
    let kind = (declaration.events.iter())
        .find(|kind| kind.name == binding.event)
        .expect("the binding's event kind is declared");
    let Reading::Combined { measure, .. } = &binding.reading else {
        panic!("a reading of a measure is shown: {binding:?}");
    };
    assert!(
        kind.measures
            .iter()
            .any(|declared| declared.name == *measure)
    );
    let [choice] = &binding.reads[..] else {
        panic!("one entry is shown: {binding:?}");
    };
    assert!(kind.dimensions.contains(&choice.dimension), "{choice:?}");
    let feature = text("spec/products/reading-list/shelf/add-a-book.yaml");
    let attributes = feature.split_once("\nqualityAttributes:\n").unwrap().1;
    let key = format!("  - key: {}\n", binding.quality_attribute);
    assert!(attributes.starts_with(&key), "{key}");
}
