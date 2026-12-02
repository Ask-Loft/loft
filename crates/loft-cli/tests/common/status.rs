//! Running `loft status` and reading its JSON.

use std::process::Output;

use serde_json::Value;
use software_plant::{Clock, GitScenario};

use crate::common::{EPOCH, Scratch, schema};

pub fn json(output: &Output) -> Value {
    schema::conforming(&output.stdout, crate::schema_json!("status"))
}

pub fn status(scratch: &Scratch, args: &[&str], git: &GitScenario) -> Output {
    let mut all = vec!["status"];
    all.extend_from_slice(args);
    scratch.loft_with(&all, Some(git), &Clock::fixed(EPOCH))
}
