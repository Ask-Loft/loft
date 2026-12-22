//! The fields of a native hook object, each read as the text or the id it should be, and one that
//! has several names read under all of them. Every refusal is in the fixed words its caller gives.

use serde_json::{Map, Value};

pub type Fields = Map<String, Value>;

/// What is read of a hook, or why the hook is refused.
pub type Result<T> = std::result::Result<T, &'static str>;

/// The most bytes of a client's own id for a turn or a call.
const ID: usize = 256;

/// The value `hook` gives under either of `names`, refused as `two` where it gives two.
pub fn one<'a>(hook: &'a Fields, names: [&str; 2], two: &'static str) -> Result<Option<&'a Value>> {
    match names.map(|name| hook.get(name)) {
        [Some(one), Some(other)] if one != other => Err(two),
        [one, other] => Ok(one.or(other)),
    }
}

/// The text of `value`, where it is given, refused as `wrong` where it is no text.
pub fn text<'a>(value: Option<&'a Value>, wrong: &'static str) -> Result<Option<&'a str>> {
    let given = value.filter(|value| !value.is_null());
    given.map(|value| value.as_str().ok_or(wrong)).transpose()
}

/// The id `value` gives a turn or a call: none where it gives none that could be one, which counts
/// as unsaid.
pub fn id(value: &Value) -> Option<&str> {
    let id = value.as_str().filter(|id| !id.trim().is_empty());
    id.filter(|id| id.len() <= ID)
}
