//! The format reference's section on `spec/berth.yaml` against the reader of that file: each
//! record's fields in order, marked as the reader takes them; each reading with the fields it
//! takes, each window and each unit; and a declaration the reader accepts.

use std::collections::BTreeMap;

use loftspec::base::monitoring::{
    Choice, Declaration, EventKind, EventSource, Measure, MonitoringBinding, Reading, ReadingName,
    Unit, Window,
};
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

/// The one entry of a list whose dash stands at `indent`: a record of `fields`, each with the
/// text after its colon, without the field that `lacking` names.
fn entry(indent: usize, record: &str, fields: &[(&str, String)], lacking: Lacking) -> String {
    let kept = fields.iter().filter(|(name, _)| (record, *name) != lacking);
    let lines: Vec<String> = kept
        .map(|(name, value)| format!("{name}:{value}"))
        .collect();
    let margin = " ".repeat(indent);
    format!("\n{margin}- {}", lines.join(&format!("\n{margin}  ")))
}

/// A declaration that holds every field `reading` takes, with an entry that lists its values
/// under `side`, without the field that `lacking` names.
fn declared(reading: ReadingName, side: &str, lacking: Lacking) -> String {
    let entry = |indent, record, fields: &[(&str, String)]| entry(indent, record, fields, lacking);
    let plain = |text: &str| format!(" {text}");
    let source = entry(2, SOURCE, &[("name", plain("shelf"))]);
    let event = [
        ("name", plain("search")),
        ("dimensions", "\n      - outcome".to_owned()),
        (
            "measures",
            entry(6, MEASURE, &[("name", plain("duration_ms"))]),
        ),
    ];
    let values = "\n          - failed".to_owned();
    let chosen = entry(6, ENTRY, &[("dimension", plain("outcome")), (side, values)]);
    let mut binding = vec![
        ("name", plain("failed_searches")),
        (
            "qualityAttribute",
            plain("00000000-0000-7000-8000-000000000001"),
        ),
        ("event", plain("search")),
        ("reading", plain(reading.as_str())),
        ("window", plain("1h")),
        ("minimumSample", plain("1")),
        ("sources", "\n      - shelf".to_owned()),
        ("reads", chosen.clone()),
    ];
    binding.extend(reading.fields().iter().map(|field| match *field {
        "measure" => (*field, plain("duration_ms")),
        "threshold" => (*field, plain("500")),
        "counts" => (*field, chosen.clone()),
        other => panic!("no text is given for `{other}`"),
    }));
    let fields = [
        ("sources", source),
        ("events", entry(2, EVENT, &event)),
        ("bindings", entry(2, BINDING, &binding)),
    ];
    let kept = fields
        .iter()
        .filter(|(name, _)| (DECLARATION, *name) != lacking);
    let lines: Vec<String> = kept
        .map(|(name, value)| format!("{name}:{value}\n"))
        .collect();
    lines.concat()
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

#[test]
fn each_window_and_each_unit_of_the_format_is_listed_and_no_other() {
    let tables = field_tables(&format());
    let listed = |record: &str, field: &str| -> Vec<String> {
        let (_, mark) = (tables[record].iter())
            .find(|(name, _)| name == field)
            .unwrap_or_else(|| panic!("{record} has no `{field}`"));
        spans(mark).into_iter().map(str::to_owned).collect()
    };
    assert_eq!(listed(BINDING, "window"), Window::NAMES);
    let units: Vec<String> = Unit::NAMES.iter().map(|unit| format!("_{unit}")).collect();
    assert_eq!(listed(MEASURE, "name"), units);
}

#[test]
fn the_declaration_shown_is_read_and_its_binding_names_what_the_example_holds() {
    let tree = examples(&format()).tree;
    let text = |path: &str| &tree.iter().find(|(file, _)| file == path).unwrap().1;
    let declaration = read_declaration(text("spec/berth.yaml").as_bytes()).unwrap();
    let [binding] = &declaration.bindings[..] else {
        panic!("one binding is shown: {declaration:?}");
    };
    assert_eq!(declaration.sources.len(), 1, "the binding names no source");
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
