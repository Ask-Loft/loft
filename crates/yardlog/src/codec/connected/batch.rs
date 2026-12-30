//! A batch of versions, `yardlog-batch/1`: what one request carries to Yard Server. Each version
//! goes as the JSON form of its record in its stage's file, written from the same tree of fields
//! as the YAML and in the same order, so the file and the batch cannot drift apart; beside it,
//! not inside it, go the keys that place it and its block's kind and id. A `loft` block's report,
//! which the file holds as JSON text, goes as the JSON it holds. A version of a session's
//! activity file or totals file goes as the JSON form of the file, beside the keys of its Yard
//! Log, its session and the file's kind; a version of the branch's position, `git.yaml`,
//! likewise, beside the key of its Yard Log; and a version of Yard Log's passport, seven fields of
//! its root, beside the key of its Yard Log.
//!
//! A record differs from what Yard Log's files hold in three things, so that every copy of Yard
//! Log gives the same contents of a version and none names the person: it leaves out the mark
//! `arrived`, which tells of the copy and not of the version, it leaves out the `takenBy` of a
//! decision that the person took, and each string among its values goes as [`clean`] gives it,
//! without the names of accounts in home directories' paths. The names of members, the keys and
//! the ids beside a version go as they are.
//!
//! The records are written as JSON text rather than as `serde_json` values, whose objects keep
//! no order of their members.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use loft_common::yaml::{Node, Out, Scalar, Style, Value};
use serde_json::value::RawValue;

use super::cleaning::clean;
use crate::actor::act::Act;
use crate::codec::write_version;
use crate::log::{Block, Root, Version};
use crate::record::body::{Body, TakenBy};
use crate::record::keys::{Key, StageKey, VersionKey, YardLogKey};

/// The format a batch of versions names.
pub const FORMAT: &str = "yardlog-batch/1";

/// What the record of a version of a session's file names itself.
const SESSION: &str = "session";

/// The most records a batch carries.
pub const MOST_RECORDS: usize = 16;

/// The most bytes of entry files a batch carries, 1 MiB, unless one entry alone is larger. A
/// record is smaller than the entry that holds it, so the batch's body is no larger.
pub const MOST_BYTES: u64 = 1024 * 1024;

/// The record of `version` of `block`, in the stage `stage` of the Yard Log `yard_log`, as JSON
/// text. A stage's version names the stage as its block.
#[must_use]
pub fn record(yard_log: YardLogKey, stage: StageKey, block: &Block, version: &Version) -> String {
    let mut text = String::from("{\"record\":\"version\"");
    for (name, value) in [
        ("yardLog", yard_log.to_string()),
        ("stage", stage.to_string()),
        ("block", block.key.to_string()),
        ("kind", block.kind.as_str().to_owned()),
        ("id", block.id.as_str().to_owned()),
    ] {
        let _ = write!(text, ",{}:{}", string(name), string(&value));
    }
    text.push_str(",\"version\":");
    let Out::Mapping(fields) = write_version(version, None) else {
        unreachable!("a version is written as a mapping of fields")
    };
    let by_the_person = matches!(&version.body, Body::Decision(decision)
        if matches!(decision.taken_by, Some(TakenBy::Person { .. })));
    let members = fields
        .iter()
        .filter(|(name, _)| !(by_the_person && *name == "takenBy"));
    separated(&mut text, ('{', '}'), members, |text, (name, value)| {
        member(text, name);
        match (&version.body, *name) {
            (Body::Loft(loft), "report") => {
                let mut report = serde_json::Value::from(&loft.report);
                clean_strings(&mut report);
                text.push_str(&report.to_string());
            }
            _ => json(value, text),
        }
    });
    text.push('}');
    text
}

/// The record of the version `key` of a session's file of the kind `kind`, `activity` or
/// `tokens`, in the Yard Log `yard_log`, whose bytes are `file`, as JSON text: `None` where the
/// file does not read.
#[must_use]
pub fn session_record(
    yard_log: YardLogKey,
    session: &str,
    kind: &str,
    key: VersionKey,
    file: &[u8],
) -> Option<String> {
    let file = read_file(file)?;
    Some(session_fields(yard_log, session, kind, &file).text(Some(key)))
}

/// Which session's file a record is of: its Yard Log, its session and its kind, `activity` or
/// `tokens`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFileOf {
    pub yard_log: YardLogKey,
    pub session: String,
    pub kind: String,
}

impl SessionFileOf {
    /// The file that `record`, the JSON text of a record, holds a version of: `None` where it is
    /// a record of anything else.
    #[must_use]
    pub fn read(record: &str) -> Option<Self> {
        let fields: BTreeMap<String, &RawValue> = serde_json::from_str(record).ok()?;
        let text = |name| serde_json::from_str::<String>(fields.get(name)?.get()).ok();
        if text("record")? != SESSION {
            return None;
        }
        let yard_log: Key = serde_json::from_str(fields.get("yardLog")?.get()).ok()?;
        Some(Self {
            yard_log: YardLogKey::new(yard_log),
            session: text("session")?,
            kind: text("kind")?,
        })
    }
}

/// The record of a session's file of the kind `kind`, read as `file`, but for its version's key.
pub(super) fn session_fields(
    yard_log: YardLogKey,
    session: &str,
    kind: &str,
    file: &Node,
) -> Unkeyed {
    let fields = vec![
        ("yardLog", yard_log.to_string()),
        ("session", session.to_owned()),
        ("kind", kind.to_owned()),
    ];
    Unkeyed::of_file(SESSION, fields, file)
}

/// The record of the version `key` of the branch's position, `git.yaml`, in the Yard Log
/// `yard_log`, whose bytes are `file`, as JSON text: `None` where the file does not read.
#[must_use]
pub fn git_record(yard_log: YardLogKey, key: VersionKey, file: &[u8]) -> Option<String> {
    Some(git_fields(yard_log, &read_file(file)?).text(Some(key)))
}

/// The record of a `git.yaml`, read as `file`, but for its version's key.
pub(super) fn git_fields(yard_log: YardLogKey, file: &Node) -> Unkeyed {
    Unkeyed::of_file("git", vec![("yardLog", yard_log.to_string())], file)
}

/// Yard Log's passport, as its root holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passport(Out);

/// Yard Log's passport: of `root`, its branch, base branch and title, the times of
/// the Acts that opened and closed it, its parent and the keys of the Yard Logs merged into it,
/// in that order, with `null` for a close or a parent it does not hold.
#[must_use]
pub fn passport(root: &Root) -> Passport {
    let time = |act: &Act| Out::Token(act.at.to_string());
    let parent = root.parent.map_or(Out::Null, |parent| {
        Out::Mapping(vec![
            ("key", Out::Token(parent.key.to_string())),
            ("openedBy", Out::Token(parent.opened_by.to_string())),
        ])
    });
    let merged = root.merged.iter().map(|key| Out::Token(key.to_string()));
    Passport(Out::Mapping(vec![
        ("branch", Out::Text(root.branch.clone())),
        ("base", Out::Text(root.base.clone())),
        ("title", Out::Text(root.title.clone())),
        ("opened", time(&root.opened)),
        ("closed", root.closed.as_ref().map_or(Out::Null, time)),
        ("parent", parent),
        ("merged", Out::Sequence(merged.collect())),
    ]))
}

/// The record of the version `key` of `passport`, the passport of the Yard Log `yard_log`, as
/// JSON text.
#[must_use]
pub fn root_record(yard_log: YardLogKey, key: VersionKey, passport: &Passport) -> String {
    root_fields(yard_log, passport).text(Some(key))
}

/// The record of `passport`, but for its version's key.
pub(super) fn root_fields(yard_log: YardLogKey, passport: &Passport) -> Unkeyed {
    let mut contents = String::new();
    json(&passport.0, &mut contents);
    Unkeyed {
        record: "root",
        fields: vec![("yardLog", yard_log.to_string())],
        contents,
    }
}

/// What the bytes of a file of Yard Log's folder read as, where they read.
fn read_file(file: &[u8]) -> Option<Node> {
    loft_common::yaml::read(file).ok()?
}

/// A record of a file or of the passport, whose version holds a key and its contents, without the
/// key.
pub(super) struct Unkeyed {
    record: &'static str,
    /// What stands beside the version.
    fields: Vec<(&'static str, String)>,
    /// The contents, as JSON text.
    contents: String,
}

impl Unkeyed {
    /// The record of the kind `record` of a file that reads as `file`, beside `fields`: the file
    /// goes as the JSON form of its YAML.
    fn of_file(record: &'static str, fields: Vec<(&'static str, String)>, file: &Node) -> Self {
        let mut contents = String::new();
        read_json(&file.value, &mut contents);
        Self {
            record,
            fields,
            contents,
        }
    }

    /// The JSON text of the record, its version's `key` a member of the version where it is given.
    pub(super) fn text(&self, key: Option<VersionKey>) -> String {
        let mut text = format!("{{\"record\":{}", string(self.record));
        for (name, value) in &self.fields {
            let _ = write!(text, ",{}:{}", string(name), string(value));
        }
        text.push_str(",\"version\":{");
        if let Some(key) = key {
            let _ = write!(text, "\"key\":{},", string(&key.to_string()));
        }
        let _ = write!(text, "\"contents\":{}}}}}", self.contents);
        text
    }
}

/// A value read from YAML as JSON, as [`json`] writes one: a plain scalar as the JSON scalar it
/// reads as, or a string where it reads as none, and a quoted or literal scalar as a string.
fn read_json(value: &Value, text: &mut String) {
    match value {
        Value::Mapping(entries) => separated(text, ('{', '}'), entries.iter(), |text, entry| {
            member(text, &entry.key);
            read_json(&entry.value.value, text);
        }),
        Value::Sequence(items) => separated(text, ('[', ']'), items.iter(), |text, item| {
            read_json(&item.value, text);
        }),
        Value::Scalar(Scalar {
            style: Style::Plain,
            text: value,
        }) => plain(value, text),
        Value::Scalar(scalar) => text.push_str(&cleaned(&scalar.text)),
        Value::Empty => text.push_str("null"),
    }
}

/// Whether a batch that holds `record` alone carries no more than [`MOST_BYTES`].
#[must_use]
pub fn fits_alone(record: &str) -> bool {
    batch(&[record]).len() as u64 <= MOST_BYTES
}

/// A batch of versions holding `records`, each the JSON text of a record, in order.
#[must_use]
pub fn batch<S: AsRef<str>>(records: &[S]) -> String {
    let mut text = format!("{{\"format\":{},\"records\":", string(FORMAT));
    separated(&mut text, ('[', ']'), records.iter(), |text, record| {
        text.push_str(record.as_ref());
    });
    text.push('}');
    text
}

/// `value` as JSON: a mapping as an object in the order written, a sequence as an array, text
/// and tokens as strings, an integer as a number, and a plain value as the JSON scalar it reads
/// as, or a string where it reads as none.
fn json(value: &Out, text: &mut String) {
    match value {
        Out::Mapping(fields) => object(fields.iter().map(|(name, value)| (*name, value)), text),
        Out::Map(entries) => object(
            entries.iter().map(|(name, value)| (name.as_str(), value)),
            text,
        ),
        Out::Sequence(items) => separated(text, ('[', ']'), items.iter(), |text, item| {
            json(item, text);
        }),
        Out::Token(value) | Out::Text(value) => text.push_str(&cleaned(value)),
        Out::Integer(value) => {
            let _ = write!(text, "{value}");
        }
        Out::Plain(value) => plain(value, text),
        Out::Null => text.push_str("null"),
    }
}

/// A plain scalar as the JSON scalar it reads as, `null`, a boolean or a number, or a string where
/// it reads as none of them.
fn plain(value: &str, text: &mut String) {
    match serde_json::from_str::<serde_json::Value>(value) {
        Ok(
            scalar @ (serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)),
        ) => {
            text.push_str(&scalar.to_string());
        }
        _ => text.push_str(&cleaned(value)),
    }
}

fn object<'a>(members: impl Iterator<Item = (&'a str, &'a Out)>, text: &mut String) {
    separated(text, ('{', '}'), members, |text, (name, value)| {
        member(text, name);
        json(value, text);
    });
}

/// `items` written by `each` between the brackets `open` and `close`, separated by commas.
fn separated<T>(
    text: &mut String,
    (open, close): (char, char),
    items: impl Iterator<Item = T>,
    mut each: impl FnMut(&mut String, T),
) {
    text.push(open);
    for (n, item) in items.enumerate() {
        if n > 0 {
            text.push(',');
        }
        each(text, item);
    }
    text.push(close);
}

/// The name of a member and its colon.
fn member(text: &mut String, name: &str) {
    text.push_str(&string(name));
    text.push(':');
}

/// `value` as a JSON string.
fn string(value: &str) -> String {
    serde_json::to_string(value).expect("a string always writes as JSON")
}

/// `value`, a string among a record's values, cleaned, as a JSON string.
fn cleaned(value: &str) -> String {
    string(&clean(value))
}

/// Cleans each string of `value`, at any depth, and no name of a member.
fn clean_strings(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) => {
            if let Cow::Owned(cleaned) = clean(text) {
                *text = cleaned;
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(clean_strings),
        serde_json::Value::Object(members) => members.values_mut().for_each(clean_strings),
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}
