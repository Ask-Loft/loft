//! The JSON a command reads from `--input`: a file, or standard input for `-`. Input that cannot
//! be read, or is not JSON, is a usage error that names `--input`. [`raw`] tells of a field given
//! twice too: readers of JSON differ on which of the two counts, so a command that takes a caller
//! or a file from its input can refuse both.

use std::fmt;
use std::fs;
use std::io::{self, Read as _};
use std::path::Path;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::failure::Failure;

/// The text of `input`, as it was given.
fn text(input: &Path) -> Result<String, Failure> {
    if input == Path::new("-") {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| Failure::Usage(format!("--input: standard input: {error}")))?;
        Ok(text)
    } else {
        fs::read_to_string(input)
            .map_err(|error| Failure::Usage(format!("--input: {}: {error}", input.display())))
    }
}

pub fn json(input: &Path) -> Result<Value, Failure> {
    parsed(&text(input)?)
}

/// The JSON of `input`, and whether any object of it gives a field twice.
pub fn raw(input: &Path) -> Result<(Value, bool), Failure> {
    let given: Given = parsed(&text(input)?)?;
    Ok((given.value, given.twice))
}

/// The JSON `text` is, where none of its objects gives a field twice.
pub fn once(text: &[u8]) -> Option<Value> {
    let given: Given = serde_json::from_slice(text).ok()?;
    (!given.twice).then_some(given.value)
}

fn parsed<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, Failure> {
    serde_json::from_str(text)
        .map_err(|error| Failure::Usage(format!("--input: not JSON: {error}")))
}

/// A JSON value, and whether any object of it gives a field twice, by its name with its escapes
/// read. The whole text is read either way, so that one that is no JSON is told apart, and to no
/// greater depth than `serde_json` reads any value.
struct Given {
    value: Value,
    twice: bool,
}

impl<'de> Deserialize<'de> for Given {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(GivenVisitor)
    }
}

impl Given {
    /// `value`, which holds no object.
    fn plain(value: impl Into<Value>) -> Self {
        let value = value.into();
        Self {
            value,
            twice: false,
        }
    }
}

struct GivenVisitor;

impl<'de> Visitor<'de> for GivenVisitor {
    type Value = Given;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Given, E> {
        Ok(Given::plain(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Given, E> {
        Ok(Given::plain(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Given, E> {
        Ok(Given::plain(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Given, E> {
        Ok(Given::plain(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Given, E> {
        Ok(Given::plain(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Given, E> {
        Ok(Given::plain(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Given, A::Error> {
        let mut twice = false;
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<Given>()? {
            twice |= item.twice;
            items.push(item.value);
        }
        Ok(Given {
            value: Value::Array(items),
            twice,
        })
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Given, A::Error> {
        let mut twice = false;
        let mut fields = Map::new();
        while let Some((name, field)) = map.next_entry::<String, Given>()? {
            twice |= field.twice;
            twice |= fields.insert(name, field.value).is_some();
        }
        Ok(Given {
            value: Value::Object(fields),
            twice,
        })
    }
}
