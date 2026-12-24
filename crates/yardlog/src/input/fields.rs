//! Reading one block's fields from the JSON an agent wrote, gathering every fault rather than
//! stopping at the first.

use pulldown_cmark::{Event, Parser, Tag};
use serde_json::{Map, Value};

use crate::record::keys::{Handle, Key};
use crate::record::line::SPEC_APPROVED;

/// A fault in a batch: the block, by its id or its place in the batch, the field, and what is
/// wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub block: String,
    pub field: String,
    pub message: String,
}

/// The fields of one block, as they are read.
pub(super) struct Fields<'a> {
    map: &'a Map<String, Value>,
    pub(super) block: String,
    faults: Vec<Fault>,
    read: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    pub(super) fn assignee(&mut self) -> Option<crate::Agent> {
        let value = self.take("assignee")?;
        match crate::actor::identity::agent(value) {
            Ok(agent) => Some(agent),
            Err(error) => {
                self.fault("assignee", error);
                None
            }
        }
    }

    pub(super) fn new(map: &'a Map<String, Value>, block: String) -> Self {
        Self {
            map,
            block,
            faults: Vec::new(),
            read: Vec::new(),
        }
    }

    pub(super) fn fault(&mut self, field: &str, message: impl Into<String>) {
        self.faults.push(Fault {
            block: self.block.clone(),
            field: field.to_owned(),
            message: message.into(),
        });
    }

    /// Whether a fault was found at `field`, or at a field under it, as `options.label` is
    /// under `options`.
    pub(super) fn has_fault_at(&self, field: &str) -> bool {
        self.faults.iter().any(|fault| {
            fault.field == field
                || fault
                    .field
                    .strip_prefix(field)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// Takes `faults`, found in a part of this block, as faults under `field`.
    pub(super) fn adopt(&mut self, field: &str, faults: Vec<Fault>) {
        self.faults.extend(faults.into_iter().map(|fault| Fault {
            field: format!("{field}.{}", fault.field),
            ..fault
        }));
    }

    /// The faults found, without checking for fields left unread.
    pub(super) fn into_faults(self) -> Vec<Fault> {
        self.faults
    }

    fn take(&mut self, name: &'static str) -> Option<&'a Value> {
        self.read.push(name);
        self.map.get(name).filter(|value| !value.is_null())
    }

    /// Whether the field `name` is given, though it be empty.
    pub(super) fn given(&mut self, name: &'static str) -> bool {
        self.take(name).is_some()
    }

    /// Whether the field `name` is given as `null`, which asks a block written again to hold it
    /// no longer, where a field left out keeps what it held.
    pub(super) fn nulled(&mut self, name: &'static str) -> bool {
        self.read.push(name);
        self.map.get(name).is_some_and(Value::is_null)
    }

    /// A text that must be given and not be blank.
    pub(super) fn text(&mut self, name: &'static str) -> String {
        match self.take(name) {
            Some(Value::String(text)) if !text.trim().is_empty() => text.clone(),
            Some(Value::String(_)) => {
                self.fault(name, "is blank");
                String::new()
            }
            Some(_) => {
                self.fault(name, "is not text");
                String::new()
            }
            None => {
                self.fault(name, "is required");
                String::new()
            }
        }
    }

    /// A text that may be left out; given blank, it is taken as left out.
    pub(super) fn optional_text(&mut self, name: &'static str) -> Option<String> {
        match self.take(name)? {
            Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
            Value::String(_) => None,
            _ => {
                self.fault(name, "is not text");
                None
            }
        }
    }

    /// Markdown, which may be empty.
    pub(super) fn markdown(&mut self, name: &'static str) -> String {
        match self.take(name) {
            Some(Value::String(text)) => text.clone(),
            Some(_) => {
                self.fault(name, "is not text");
                String::new()
            }
            None => {
                self.fault(name, "is required");
                String::new()
            }
        }
    }

    /// An approval's Markdown, which one that serves spec approved, or that answers an intent,
    /// may leave out.
    pub(super) fn markdown_unless_answered(&mut self) -> String {
        let is_answer = self.given("answers")
            || self.given("open")
            || (self.map.get("gate").and_then(Value::as_str)) == Some(SPEC_APPROVED);
        if is_answer && !self.given("markdown") {
            return String::new();
        }
        self.markdown("markdown")
    }

    /// The number `name`, which must be given, from 1.
    pub(super) fn number(&mut self, name: &'static str) -> u32 {
        let given = self.take(name);
        let number = (given.and_then(Value::as_u64)).and_then(|number| u32::try_from(number).ok());
        number.filter(|number| *number > 0).unwrap_or_else(|| {
            let message = given.map_or("is required", |_| "is not a whole number from 1");
            self.fault(name, message);
            0
        })
    }

    /// The number `name`, from 1, where it is given.
    pub(super) fn optional_number(&mut self, name: &'static str) -> Option<u32> {
        let given = self.take(name)?;
        let number = given.as_u64().and_then(|number| u32::try_from(number).ok());
        let number = number.filter(|number| *number > 0);
        if number.is_none() {
            self.fault(name, "is not a whole number from 1");
        }
        number
    }

    /// The count `name`, which must be given: a whole number of 0 or more.
    pub(super) fn count(&mut self, name: &'static str) -> u32 {
        let given = self.take(name);
        let count = (given.and_then(Value::as_u64)).and_then(|count| u32::try_from(count).ok());
        count.unwrap_or_else(|| {
            let message = given.map_or("is required", |_| "is not a whole number of 0 or more");
            self.fault(name, message);
            0
        })
    }

    /// Markdown that holds no raw HTML.
    pub(super) fn plain_markdown(&mut self, name: &'static str) -> Option<String> {
        let Value::String(text) = self.take(name)? else {
            self.fault(name, "is not text");
            return None;
        };
        if holds_html(text) {
            self.fault(name, "holds raw HTML, which a note may not");
        }
        Some(text.clone())
    }

    /// A path relative to the tree, which may be left out: never one of the machine's own.
    pub(super) fn relative_path(&mut self, name: &'static str) -> Option<String> {
        let path = self.optional_text(name)?;
        if !is_relative(&path) {
            self.fault(name, "is not a path relative to the tree");
        }
        Some(path)
    }

    pub(super) fn flag(&mut self, name: &'static str) -> bool {
        match self.take(name) {
            Some(Value::Bool(flag)) => *flag,
            Some(_) => {
                self.fault(name, "is not true or false");
                false
            }
            None => false,
        }
    }

    /// A word of a closed set, read by `parse`, which `words` lists.
    pub(super) fn word<T>(
        &mut self,
        name: &'static str,
        parse: fn(&str) -> Option<T>,
        words: &str,
    ) -> Option<T> {
        let found = self.take(name)?;
        let parsed = found.as_str().and_then(parse);
        if parsed.is_none() {
            self.fault(name, format!("is not one of {words}"));
        }
        parsed
    }

    pub(super) fn handle(&mut self, name: &'static str) -> Option<Handle> {
        let Value::String(text) = self.take(name)? else {
            self.fault(name, "is not text");
            return None;
        };
        Handle::parse(text)
            .map_err(|error| self.fault(name, error.to_string()))
            .ok()
    }

    pub(super) fn key(&mut self, name: &'static str, value: &Value) -> Option<Key> {
        let parsed = value.as_str().map(Key::parse);
        match parsed {
            Some(Ok(key)) => Some(key),
            Some(Err(error)) => {
                self.fault(name, error.to_string());
                None
            }
            None => {
                self.fault(name, "is not a key");
                None
            }
        }
    }

    /// A field's value as written, for a reader of its own.
    pub(super) fn raw(&mut self, name: &'static str) -> Option<&'a Value> {
        self.take(name)
    }

    pub(super) fn list(&mut self, name: &'static str) -> Option<&'a Vec<Value>> {
        let Value::Array(items) = self.take(name)? else {
            self.fault(name, "is not a list");
            return None;
        };
        Some(items)
    }

    /// Refuses each field the block's kind does not read.
    pub(super) fn finish(mut self) -> Vec<Fault> {
        let mut extra: Vec<&String> = self
            .map
            .keys()
            .filter(|name| !self.read.contains(&name.as_str()))
            .collect();
        extra.sort();
        let gated = self.map.contains_key("gate");
        for name in extra {
            let message = match name.as_str() {
                "outcome" | "outcomes" if gated => GATE_OUTCOME,
                _ => refusal(name),
            };
            self.fault(name, message);
        }
        self.faults
    }
}

/// Why an agent may not write the outcome of a block that serves a gate.
const GATE_OUTCOME: &str =
    "only the person passes a gate, by approving the block that serves it; send the block";

/// Why an agent may not write an Assembly's section.
pub(super) const ASSEMBLY_SECTION: &str = "only `loft yard assembly start` makes Yard Log an \
     Assembly's, and Yard Client keeps its `assembly` section";

/// Why a field that is not one of the kind's own is refused.
fn refusal(name: &str) -> &'static str {
    match name {
        "key" => "is minted by `loft`, never given",
        "answer" | "answers" | "outcome" | "outcomes" => "only the person may answer or decide",
        "listed" | "started" | "ended" | "listedAt" | "startedAt" | "endedAt" => {
            "is recorded by `loft` from the writes that change the state"
        }
        "report" | "recorded" => "is computed by `loft` from its own library, never given",
        "number" => "is given by `loft`",
        "assembly" => ASSEMBLY_SECTION,
        "commit" => "is recorded by `loft` as the branch's head when the task is made done",
        "subAssemblyKey" | "subAssemblyBranch" => {
            "is recorded by `loft` when it starts the sub-assembly the task names"
        }
        "cycle" => {
            "is recorded by `loft` as the Assembly's cycle under way when the version is written"
        }
        "repeats" => "is recorded by `loft` as the version it wrote again into a cycle of Build",
        _ => "is not a field of this kind",
    }
}

/// Whether Markdown holds raw HTML, as a block or inline.
fn holds_html(markdown: &str) -> bool {
    Parser::new(markdown).any(|event| {
        matches!(
            event,
            Event::Html(_) | Event::InlineHtml(_) | Event::Start(Tag::HtmlBlock)
        )
    })
}

/// Whether a path is relative and stays within the tree: no root, home, drive or `..` segment.
fn is_relative(path: &str) -> bool {
    let is_drive = path.as_bytes().get(1) == Some(&b':');
    !(path.starts_with(['/', '\\', '~']) || is_drive)
        && path.split(['/', '\\']).all(|segment| segment != "..")
}
