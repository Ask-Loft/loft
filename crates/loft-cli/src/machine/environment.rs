//! The environment variables `loft` reads. A variable set to the empty string counts as unset,
//! so `LOFT_TELEMETRY=` reads as no setting at all.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// The value of the environment variable `name`, when it is set and not empty.
pub fn value(name: &str) -> Option<OsString> {
    env::var_os(name).filter(|value| !value.is_empty())
}

/// The directory the variable `name` gives a program, or else `default` in the person's home: none where
/// it is no absolute path, which would lead to one from wherever `loft` runs.
pub fn directory(name: &str, default: &str) -> Option<PathBuf> {
    let named = value(name).map(PathBuf::from);
    named
        .or_else(|| env::home_dir().map(|home| home.join(default)))
        .filter(|directory| directory.is_absolute())
}

/// [`value`] as text, when it is also valid Unicode.
pub fn text(name: &str) -> Option<String> {
    value(name)?.into_string().ok()
}
