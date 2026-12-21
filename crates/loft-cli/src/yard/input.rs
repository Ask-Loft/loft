//! The JSON a command reads from `--input`: a file, or standard input for `-`. Input that cannot
//! be read, or is not JSON, is a usage error that names `--input`.

use std::fs;
use std::io::{self, Read as _};
use std::path::Path;

use serde_json::Value;

use super::failure::Failure;

/// The text of `input`, as it was given.
pub fn text(input: &Path) -> Result<String, Failure> {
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
    serde_json::from_str(&text(input)?)
        .map_err(|error| Failure::Usage(format!("--input: not JSON: {error}")))
}
