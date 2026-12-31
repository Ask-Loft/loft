//! The strict reading of the monitoring declaration, `spec/berth.yaml`. Its author alone writes
//! it, so it is no record of the schema, which also says how `loft fmt` lays a file out. Each
//! departure from its shape is an error at its line and column, and the first one in the file is
//! its one read error, as it is of a record's file: what a record lacks counts where the record
//! ends, so that a misspelled field is told rather than the field it leaves out.

mod places;

use std::cmp::Reverse;
use std::collections::BTreeSet;

use crate::base::content::ext::MAX_INTEGER;
use crate::base::monitoring::{
    Basis, BindingName, Choice, Declaration, DimensionName, EventKind, EventKindName, EventSource,
    ListedValue, Measure, MeasureName, MonitoringBinding, Reading, ReadingName, SourceName, Values,
    Window,
};
use crate::base::yaml::{self, Entry, Node, Position, Style, Value};
use crate::codec::error::{Problem, ReadError};
use crate::codec::strict::{Fields, Strict};
use crate::identity::Key;
use crate::ids::QualityAttributeId;
use crate::paths::{MONITORING, SpecPath};

pub use places::SitedDeclaration;
pub(crate) use places::{BindingPlaces, ChoicePlaces, SitedBinding};

/// The most bytes the file holds: 256 KiB.
const MAX_BYTES: usize = 262_144;

// What an error says that a value is not. `FREE_TEXT` also follows "expected".
const NAME: &str = "a name: a lowercase letter followed by at most 62 lowercase letters, digits \
                    and underscores";
const SOURCE: &str = "an event source's name: a lowercase letter or a digit followed by at most \
                      62 lowercase letters, digits, dots, underscores and hyphens";
const MEASURE: &str = "a measure's name: a lowercase letter followed by at most 62 lowercase \
                       letters, digits and underscores that end in its unit, `_ms`, `_bytes`, \
                       `_cents` or `_count`";
const FREE_TEXT: &str = "`true` without quotes; where the events carry no free text, leave \
                         `text` out";
const QUALITY_ATTRIBUTE: &str = "the key of a Quality Attribute, a lowercase hyphenated UUID";
const READING: &str = "a reading: `p95`, `p99`, `median`, `mean`, `maximum`, `minimum`, `total`, \
                       `share` or `share_over`";
const WINDOW: &str = "a window: `1h`, `2h`, `3h`, `4h`, `6h`, `8h`, `12h` or `24h`";
const THRESHOLD: &str = "a whole number from -9007199254740991 to 9007199254740991 in its \
                         shortest form, without quotes";
const MINIMUM_SAMPLE: &str = "a whole number from 1 to 9007199254740991 in its shortest form, \
                              without quotes";

/// Reads a monitoring declaration from the bytes of its file. What its bindings name is looked
/// up nowhere, neither in the declaration nor in a document.
///
/// # Errors
///
/// The first departure from the file's shape, at its line and column, or a file longer than
/// 262,144 bytes.
pub fn read_declaration(bytes: &[u8]) -> Result<Declaration, ReadError> {
    read_declaration_sited(bytes).map(SitedDeclaration::into_declaration)
}

/// Reads a monitoring declaration from the bytes of its file, with the place of each part of its
/// bindings that a finding can stand at.
///
/// # Errors
///
/// As [`read_declaration`].
pub fn read_declaration_sited(bytes: &[u8]) -> Result<SitedDeclaration, ReadError> {
    let path = SpecPath::new(MONITORING);
    if bytes.len() > MAX_BYTES {
        let long = format!(
            "the file holds {} bytes; a monitoring declaration holds at most {MAX_BYTES}",
            bytes.len()
        );
        return Err(ReadError::at(&path, None, Problem::Shape(long)));
    }
    let root = yaml::read(bytes).map_err(|error| ReadError::yaml(&path, error))?;
    let Some(root) = root else {
        let empty = Problem::Expected("a monitoring declaration; the file is empty");
        return Err(ReadError::at(&path, Some(Position::new(1, 1)), empty));
    };
    let mut reader = Reader::default();
    let declaration = reader.declaration(&root);
    match reader.fault {
        None => Ok(SitedDeclaration::new(declaration, &root)),
        Some((_, position, problem)) => Err(ReadError::at(&path, position, problem)),
    }
}

/// Reads each record of the declaration, leaving out one that is at fault, so that what it reads
/// is whole only where it met no fault.
#[derive(Default)]
struct Reader {
    /// The first fault in the file, where it is reported and what it is.
    fault: Option<(Met, Option<Position>, Problem)>,
}

/// Where reading the file from its top meets a fault: at a position, or, for a record found to lack
/// something, past the last value there, where the record that begins last ends first.
type Met = (Option<Position>, Option<Reverse<Position>>);

impl Strict for Reader {
    fn fail(&mut self, position: Option<Position>, problem: Problem) {
        self.keep((position, None), position, problem);
    }

    fn required<'a>(
        &mut self,
        node: &Node,
        fields: Fields<'a>,
        name: &'static str,
    ) -> Option<&'a Entry> {
        let entry = fields.get(name);
        if entry.is_none() {
            self.incomplete(node, Problem::MissingField(name));
        }
        entry
    }

    fn scalar<'a>(&mut self, node: &'a Node) -> Option<&'a str> {
        let text = one_line(node);
        if text.is_none() {
            let scalar = Problem::Expected("a scalar on one line");
            self.fail(Some(node.position), scalar);
        }
        text
    }
}

impl Reader {
    /// Keeps a fault that is met before the one kept so far.
    fn keep(&mut self, met: Met, position: Option<Position>, problem: Problem) {
        if self.fault.as_ref().is_none_or(|(kept, ..)| met < *kept) {
            self.fault = Some((met, position, problem));
        }
    }

    /// A fault of the record `node` as a whole, reported where it begins and met where it ends.
    fn incomplete(&mut self, node: &Node, problem: Problem) {
        let met = (Some(last(node)), Some(Reverse(node.position)));
        self.keep(met, Some(node.position), problem);
    }

    fn declaration(&mut self, root: &Node) -> Declaration {
        let fields = self.fields(root, Declaration::FIELDS);
        let sources = self.required(root, fields, "sources");
        let sources = self.listed(sources);
        let events = self.required(root, fields, "events");
        let events = self.listed(events);
        let bindings = self.listed(fields.get("bindings"));
        self.once(values(sources, "name"), "the event sources");
        self.once(values(events, "name"), "the event kinds");
        self.once(values(bindings, "name"), "the monitoring bindings");
        Declaration {
            sources: self.each(sources, Self::event_source),
            events: self.each(events, Self::event_kind),
            bindings: self.each(bindings, Self::binding),
        }
    }

    fn event_source(&mut self, node: &Node) -> Option<EventSource> {
        let fields = self.fields(node, EventSource::FIELDS);
        let name = self.needed(node, fields, "name", SOURCE, SourceName::parse)?;
        Some(EventSource { name })
    }

    fn event_kind(&mut self, node: &Node) -> Option<EventKind> {
        let fields = self.fields(node, EventKind::FIELDS);
        let name = self.needed(node, fields, "name", NAME, EventKindName::parse);
        let dimensions = self.listed(fields.get("dimensions"));
        let measures = self.listed(fields.get("measures"));
        self.once(
            dimensions.iter().chain(values(measures, "name")),
            "the dimensions and measures of the event kind",
        );
        let free_text = self.free_text(fields.get("text"), dimensions);
        let dimensions = self.each(dimensions, |reader, node| {
            reader.parsed(node, NAME, DimensionName::parse)
        });
        let measures = self.each(measures, Self::measure);
        Some(EventKind {
            name: name?,
            dimensions,
            measures,
            free_text,
        })
    }

    /// Whether an event kind's `text` says that its events may carry a free text. A dimension
    /// named `text` beside it is an error at the second of the two, since a choice by that
    /// dimension would read as one by the free text.
    fn free_text(&mut self, text: Option<&Entry>, dimensions: &[Node]) -> bool {
        let set = text.filter(|text| self.flag(&text.value, FREE_TEXT));
        let named = (dimensions.iter()).find(|node| one_line(node) == Some("text"));
        if let (Some(text), Some(dimension)) = (set, named) {
            let second = dimension.position.max(text.key_position);
            let both = "an event kind that holds `text: true` takes no dimension named `text`";
            self.fail(Some(second), Problem::Shape(both.to_owned()));
        }
        set.is_some()
    }

    fn measure(&mut self, node: &Node) -> Option<Measure> {
        let fields = self.fields(node, Measure::FIELDS);
        let name = self.needed(node, fields, "name", MEASURE, MeasureName::parse)?;
        Some(Measure { name })
    }

    fn binding(&mut self, node: &Node) -> Option<MonitoringBinding> {
        let fields = self.fields(node, MonitoringBinding::FIELDS);
        let key = |text: &str| Key::parse(text).ok().map(QualityAttributeId::new);
        let name = self.needed(node, fields, "name", NAME, BindingName::parse);
        let attribute = self.needed(node, fields, "qualityAttribute", QUALITY_ATTRIBUTE, key);
        let event = self.needed(node, fields, "event", NAME, EventKindName::parse);
        let reading = self.reading(node, fields);
        let window = self.needed(node, fields, "window", WINDOW, Window::parse);
        let minimum_sample = (fields.get("minimumSample"))
            .and_then(|entry| self.whole_number(&entry.value, 1, MINIMUM_SAMPLE))
            .map(i64::unsigned_abs);
        let sources = self.listed(fields.get("sources"));
        self.once(sources, "the event sources of the monitoring binding");
        let sources = self.each(sources, |reader, node| {
            reader.parsed(node, SOURCE, SourceName::parse)
        });
        let reads = self.choices(fields.get("reads"));
        Some(MonitoringBinding {
            name: name?,
            quality_attribute: attribute?,
            event: event?,
            reading: reading?,
            window: window?,
            minimum_sample,
            sources,
            reads,
        })
    }

    /// A monitoring binding's `reading`, with the fields it needs and none that it does not take.
    fn reading(&mut self, node: &Node, fields: Fields<'_>) -> Option<Reading> {
        let measure = (fields.get("measure"))
            .and_then(|entry| self.parsed(&entry.value, MEASURE, MeasureName::parse));
        let threshold = (fields.get("threshold"))
            .and_then(|entry| self.whole_number(&entry.value, -MAX_INTEGER, THRESHOLD));
        let counts = self.choices(fields.get("counts"));
        let name = self.needed(node, fields, "reading", READING, ReadingName::parse)?;
        for field in ["measure", "threshold", "counts"] {
            let shape = |wrong: &str| {
                let written = name.as_str();
                Problem::Shape(format!("the reading `{written}` {wrong} `{field}`"))
            };
            match (name.fields().contains(&field), fields.get(field)) {
                (true, None) => self.incomplete(node, shape("needs")),
                (false, Some(entry)) => self.fail(Some(entry.key_position), shape("takes no")),
                (true, Some(_)) | (false, None) => {}
            }
        }
        Some(match name.basis() {
            Basis::Values(aggregation) => Reading::Combined {
                measure: measure?,
                aggregation,
            },
            Basis::Counted => Reading::Share { counts },
            Basis::Over => Reading::ShareOver {
                measure: measure?,
                threshold: threshold?,
            },
        })
    }

    /// The entries of a `reads` or a `counts`.
    fn choices(&mut self, field: Option<&Entry>) -> Vec<Choice> {
        let entries = self.listed(field);
        self.once(values(entries, "dimension"), "the dimensions of the list");
        self.each(entries, Self::choice)
    }

    fn choice(&mut self, node: &Node) -> Option<Choice> {
        let fields = self.fields(node, Choice::FIELDS);
        let dimension = self.needed(node, fields, "dimension", NAME, DimensionName::parse);
        let is = fields.get("is").map(|is| self.listed_values(is));
        let not = fields.get("not").map(|not| self.listed_values(not));
        let values = match (is, not) {
            (Some(is), None) => Values::Is(is),
            (None, Some(not)) => Values::Not(not),
            (is, _) => {
                let shape = if is.is_some() {
                    "an entry holds both `is` and `not`"
                } else {
                    "an entry holds neither `is` nor `not`"
                };
                self.incomplete(node, Problem::Shape(shape.to_owned()));
                return None;
            }
        };
        Some(Choice {
            dimension: dimension?,
            values,
        })
    }

    /// The values that an `is` or a `not` lists.
    fn listed_values(&mut self, field: &Entry) -> Vec<ListedValue> {
        let items = self.listed(Some(field));
        self.once(items, "the values of the list");
        self.each(items, |reader, node| {
            reader.scalar(node).map(ListedValue::new)
        })
    }

    /// The scalar of the field `name`, which its record needs, as `parse` reads it.
    fn needed<T>(
        &mut self,
        node: &Node,
        fields: Fields<'_>,
        name: &'static str,
        expected: &'static str,
        parse: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        let entry = self.required(node, fields, name)?;
        self.parsed(&entry.value, expected, parse)
    }

    /// Whether `node` sets the flag it is written for. A plain `true` does and is the one value a
    /// flag takes, so one that is not set is left out.
    fn flag(&mut self, node: &Node, expected: &'static str) -> bool {
        if one_line(node).is_none() {
            // `parsed` would ask for any scalar on one line, where a flag takes `true` alone.
            self.fail(Some(node.position), Problem::Expected(expected));
            return false;
        }
        let set = |text: &str| (is_plain(node) && text == "true").then_some(());
        self.parsed(node, expected, set).is_some()
    }

    /// A whole number from `least` to [`MAX_INTEGER`], written as its shortest plain decimal.
    fn whole_number(&mut self, node: &Node, least: i64, expected: &'static str) -> Option<i64> {
        self.parsed(node, expected, |text| {
            let number: i64 = text.parse().ok()?;
            let shortest = is_plain(node) && number.to_string() == text;
            (shortest && (least..=MAX_INTEGER).contains(&number)).then_some(number)
        })
    }

    /// The items of a list, which holds at least one where it is written.
    fn listed<'a>(&mut self, field: Option<&'a Entry>) -> &'a [Node] {
        match field.map(|entry| &entry.value) {
            None => &[],
            Some(Node {
                value: Value::Sequence(items),
                ..
            }) => items,
            Some(other) => {
                let list = Problem::Expected("a list of at least one entry");
                self.fail(Some(other.position), list);
                &[]
            }
        }
    }

    /// What `read` reads of each of `items`.
    fn each<T>(
        &mut self,
        items: &[Node],
        mut read: impl FnMut(&mut Self, &Node) -> Option<T>,
    ) -> Vec<T> {
        items.iter().filter_map(|item| read(self, item)).collect()
    }

    /// An error where one of `nodes`, which stand among the things that `among` names, holds a
    /// text that another holds earlier in the file.
    fn once<'a>(&mut self, nodes: impl IntoIterator<Item = &'a Node>, among: &str) {
        let texts = nodes.into_iter();
        let texts = texts.filter_map(|node| Some((node.position, one_line(node)?)));
        let mut texts: Vec<(Position, &str)> = texts.collect();
        texts.sort_unstable();
        let mut seen = BTreeSet::new();
        for (position, text) in texts {
            if !seen.insert(text) {
                let twice = format!("`{text}` stands twice among {among}");
                self.fail(Some(position), Problem::Shape(twice));
            }
        }
    }
}

/// Where the last value within `node` begins.
fn last(node: &Node) -> Position {
    let within = match &node.value {
        Value::Mapping(entries) => entries.last().map(|entry| &entry.value),
        Value::Sequence(items) => items.last(),
        Value::Scalar(_) | Value::Empty => None,
    };
    within.map_or(node.position, last)
}

/// Whether `node` is a scalar written plain, neither in quotes nor as a literal block.
fn is_plain(node: &Node) -> bool {
    matches!(&node.value, Value::Scalar(scalar) if scalar.style == Style::Plain)
}

/// The text of a scalar that stands on the line of its field or its dash. A literal block is
/// none: it gives its text a line feed that its author does not see.
fn one_line(node: &Node) -> Option<&str> {
    match &node.value {
        Value::Scalar(scalar) if scalar.style != Style::Literal => Some(&scalar.text),
        _ => None,
    }
}

/// The value of the field `name` in each of `records` that has it.
fn values<'a>(records: &'a [Node], name: &str) -> impl Iterator<Item = &'a Node> {
    records.iter().filter_map(move |record| field(record, name))
}

/// The value of the field `name` of `record`, where it has one.
fn field<'a>(record: &'a Node, name: &str) -> Option<&'a Node> {
    match &record.value {
        Value::Mapping(entries) => {
            let named = entries.iter().find(|entry| entry.key == name);
            named.map(|entry| &entry.value)
        }
        _ => None,
    }
}
