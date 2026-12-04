//! `loft yard assembly check` (the Feature "Keep a dropped Assembly from the base branch"): a
//! check for a repository's CI, run on a pull request with the base revision it merges into. It
//! reads every branch's Yard Log the tree holds under `.yard/` and asks git, for each dropped
//! Assembly, whether the base revision holds its Yard Log too. It fails, with the outcome `failed`
//! and no error, while the change would bring in a dropped Assembly the base does not hold; one
//! the base holds already is reported and does not fail it. A tree with no `.yard/` passes, saying
//! it holds no Yard Log. It reads only the tree and git, and writes nothing.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::codec::ROOT;
use yardlog_store::git::YardGit;
use yardlog_store::session::branches;
use yardlog_store::{Place, YardStore};

use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::out::outln;
use crate::yard::failure::Failure;

pub const SCHEMA: &str = "loft-yard-assembly-check/1";
const PASSED: &str = "passed";
const FAILED: &str = "failed";

#[derive(Args)]
pub struct CheckArgs {
    /// The base revision the change merges into, such as `origin/main`, as git names it.
    #[arg(long, value_name = "REVISION")]
    pub base: String,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: &CheckArgs) -> Finished {
    let as_json = args.output.json();
    let (outcome, fields) = match attempt(root, &args.base) {
        Ok(checked) => checked,
        Err(failure) => return failure.finish(SCHEMA, as_json),
    };
    if as_json {
        json::print(&json::result(SCHEMA, outcome, fields.clone(), Vec::new()));
    } else {
        outln!("{}", line(outcome, &fields));
    }
    if outcome == FAILED {
        Finished::failure(FAILED)
    } else {
        Finished::success(PASSED)
    }
}

/// The line a person reads of the check.
fn line(outcome: &str, fields: &Value) -> String {
    let dropped = fields["dropped"].as_array().map_or(&[][..], Vec::as_slice);
    let kept: Vec<String> = (dropped.iter())
        .filter(|assembly| assembly["onBase"] == false)
        .map(|assembly| {
            format!(
                "{} ({}, branch {})",
                assembly["name"].as_str().unwrap_or_default(),
                assembly["key"].as_str().unwrap_or_default(),
                assembly["branch"].as_str().unwrap_or_default()
            )
        })
        .collect();
    match (outcome, fields["note"].as_str()) {
        (FAILED, _) => format!(
            "The change brings in a dropped Assembly that {} does not hold: {}",
            fields["base"].as_str().unwrap_or_default(),
            kept.join("; ")
        ),
        (_, Some(note)) => note.to_owned(),
        _ => format!(
            "No dropped Assembly the change brings in: {} dropped, all on the base",
            dropped.len()
        ),
    }
}

/// Checks the tree that holds `dir` against the base revision `base`.
fn attempt(dir: &Path, base: &str) -> Result<(&'static str, Value), Failure> {
    let git = YardGit::default();
    let place = Place::locate(&git, dir)?;
    let found = branches(&place.tree)?;
    let mut dropped = Vec::new();
    for branch in &found {
        let store = YardStore::new(place.on(branch))?;
        let Some(Ok(root)) = store.read_root()? else {
            continue;
        };
        let Some(assembly) = root.assembly.as_deref() else {
            continue;
        };
        if assembly.dropped.is_none() {
            continue;
        }
        let path = format!("{}/{ROOT}", store.folder_rel());
        let on_base = git.holds(&place.tree, base, &path)?;
        dropped.push(json!({
            "key": root.key.to_string(),
            "name": assembly.name,
            "branch": branch,
            "onBase": on_base,
        }));
    }
    let failing = dropped.iter().any(|assembly| assembly["onBase"] == false);
    let mut fields = json!({
        "tree": place.tree.display().to_string(),
        "base": base,
        "yardLog": !found.is_empty(),
        "dropped": dropped,
    });
    if found.is_empty() {
        fields["note"] =
            json!("The tree holds no Yard Log under `.yard/`, so it brings in no dropped Assembly");
    }
    Ok((if failing { FAILED } else { PASSED }, fields))
}
