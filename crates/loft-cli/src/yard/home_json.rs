//! The JSON files of `~/.yard/`: each written pretty, an object's names in order, ending in a
//! line break; a file that is not there, or does not read as an object, read as an empty one.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};
use yardlog::Time;
use yardlog_store::home::{Home, HomeFile};

use super::failure::Failure;

/// The object a file's bytes hold: empty where there are none or they hold no object.
pub fn object(bytes: Option<&[u8]>) -> Map<String, Value> {
    match bytes.map(serde_json::from_slice::<Value>) {
        Some(Ok(Value::Object(map))) => map,
        _ => Map::new(),
    }
}

/// A value's bytes as a file of `~/.yard/` holds them.
pub fn bytes(value: &impl Serialize) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value serializes");
    text.push('\n');
    text.into_bytes()
}

/// An object's bytes as a file of `~/.yard/` holds them, its names in order.
pub fn ordered(map: &Map<String, Value>) -> Vec<u8> {
    bytes(&map.iter().collect::<BTreeMap<&String, &Value>>())
}

/// Sets `name` to `value` in the object `file` holds, under `~/.yard/`'s lock, leaving the file
/// as it was where it holds that already; whether it changed.
pub fn set(home: &Home, file: HomeFile, name: &str, value: Value) -> Result<bool, Failure> {
    set_before(home, file, name, None, |_| Ok(value))
}

/// Sets `name` as [`set`] does, with the lock had by `deadline`, to what `value` makes, once it is
/// had, of the value `name` holds, where it holds one: an error of it leaves the file as it was.
pub fn set_before(
    home: &Home,
    file: HomeFile,
    name: &str,
    deadline: Option<std::time::Duration>,
    value: impl FnOnce(Option<&Value>) -> Result<Value, Failure>,
) -> Result<bool, Failure> {
    let mut changed = Ok(false);
    update(home, file, deadline, |held| {
        let mut map = object(held.as_deref());
        let value = value(map.get(name))
            .map_err(|error| changed = Err(error))
            .ok()?;
        if map.get(name) == Some(&value) {
            return None;
        }
        map.insert(name.to_owned(), value);
        changed = Ok(true);
        Some(ordered(&map))
    })?;
    changed
}

/// The time `value` holds as text; none where it holds none.
pub fn time(value: &Value) -> Option<Time> {
    value.as_str()?.parse().ok()
}

/// How long what a session did is kept, in seconds: 90 days, after which the next session that does
/// the same drops it.
pub const KEPT: u64 = 90 * 24 * 60 * 60;

/// Whether the time `at` holds lies no more than `seconds` before `now`; not where it does not read.
pub fn is_within(at: &Value, seconds: u64, now: Time) -> bool {
    time(at).is_some_and(|at| now.unix_seconds().saturating_sub(at.unix_seconds()) <= seconds)
}

/// The strings of the list `value` holds; none where it holds no list.
pub fn strings(value: &Value) -> Vec<String> {
    value.as_array().map_or_else(Vec::new, |items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(ToOwned::to_owned)
            .collect()
    })
}

/// Session and tree registration share the caller's remaining startup time.
pub fn update(
    home: &Home,
    file: HomeFile,
    deadline: Option<std::time::Duration>,
    change: impl FnOnce(Option<Vec<u8>>) -> Option<Vec<u8>>,
) -> Result<(), Failure> {
    use loft_ports::{clock::Clock as _, lock};
    let Some(until) = deadline else {
        return Ok(home.update(file, change)?);
    };
    home.update_with(file, change, |path| {
        let clock = super::clock();
        loop {
            let left = until.saturating_sub(clock.elapsed());
            if left.is_zero() {
                return Err(Failure::one(
                    "home",
                    "Yard timed out waiting for the home lock. Run `loft yard doctor`.",
                ));
            }
            if let Some(guard) = lock::try_lock(path)? {
                return Ok(guard);
            }
            clock.wait(left.min(std::time::Duration::from_millis(50)));
        }
    })
}
