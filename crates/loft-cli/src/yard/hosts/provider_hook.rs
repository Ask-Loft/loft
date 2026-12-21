//! `loft yard hook` (the Yard provider hook Feature): one native hook object of the provider that
//! `--provider` names, answered in that provider's own words, which `--format json` gives as
//! `hookOutput` in the command's document. What a provider's hook means, and what it is answered,
//! is the provider's; the command only reads the object and prints the answer. An object that
//! gives a field twice, itself or in any object within it, is refused before a provider sees it:
//! readers of JSON differ on which of the two counts, so neither may name a caller or a file.
//!
//! Every refusal is in fixed words, which hold nothing of the input or of the file that held it.
//! Every hook that cannot be answered exits 1, an unreadable `--input` included: a client that
//! follows the convention of command hooks takes an exit of 2 for a refusal of what it was about
//! to do. Only a command that names no provider exits 2, as every usage error does.

use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value, json};

use super::grok_build;
use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::yard::args::Beyond;

const SCHEMA: &str = "loft-yard-hook/1";

/// A host whose native hooks the command takes.
#[derive(Clone, Copy, ValueEnum)]
pub enum Named {
    /// Grok Build's Agents Window and its Terminal UI.
    GrokBuild,
}

impl Named {
    /// The provider's native reply to its hook object `native`, or why it is refused, in words
    /// that hold nothing of the object.
    fn answer(self, native: &Map<String, Value>, port: u16) -> Result<Value, &'static str> {
        match self {
            Self::GrokBuild => grok_build::answer(native, port),
        }
    }
}

#[derive(Args)]
pub struct HookArgs {
    /// The host whose native hook the input holds.
    #[arg(long, value_enum)]
    provider: Named,
    /// The hook object, or - for standard input.
    #[arg(long = "input", default_value = "-", value_name = "FILE")]
    source: PathBuf,
    #[command(flatten)]
    beyond: Beyond,
    #[command(flatten)]
    output: Output,
}

pub fn run(args: &HookArgs) -> Finished {
    let as_json = args.output.json();
    let answered =
        object(&args.source).and_then(|native| args.provider.answer(&native, args.beyond.port));
    match answered {
        Ok(reply) => {
            if as_json {
                let fields = json!({ "hookOutput": reply });
                json::print(&json::result(SCHEMA, "handled", fields, Vec::new()));
            } else {
                json::print(&reply);
            }
            Finished::success("handled")
        }
        Err(message) => Stop::one("yard-hook", message.to_owned()).exit(SCHEMA, as_json),
    }
}

/// The one JSON object `source` holds, each of its fields given once at every depth.
fn object(source: &Path) -> Result<Map<String, Value>, &'static str> {
    const UNREADABLE: &str = "the hook is no JSON object that can be read";
    let text = crate::yard::input::text(source).map_err(|_| UNREADABLE)?;
    let given: Given = serde_json::from_str(&text).map_err(|_| UNREADABLE)?;
    match given.value {
        Value::Object(_) if given.twice => Err("the hook gives a field twice"),
        Value::Object(fields) => Ok(fields),
        _ => Err(UNREADABLE),
    }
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
