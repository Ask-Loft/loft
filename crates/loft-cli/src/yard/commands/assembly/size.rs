//! `loft yard assembly size` (the Feature "Size the work"): the size of a piece of work, S, M, L
//! or XL, from the Features, Requirements, criteria, parts of the code and tasks the agent
//! estimates it reaches. The repository's shipped Assemblies are those Yard Client's home keeps a record of for
//! it and those whose Yard Logs the tree's `.yard/` holds as shipped, each once. Where at least
//! three of them have, by their reach, the size the work's reach gives, the size is the one their
//! median days from start to merge fall in; else it is the size the reach gives. The result gives
//! where the size came from, the size the reach alone gives, each shipped Assembly compared and
//! the bounds of each size. It reads the home and the tree and writes no file.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::assembly::sizing::shipped::reach_json;
use yardlog::assembly::sizing::{self, BOUNDS, Estimate, HISTORY};
use yardlog::record::intent::{Reach, SizeSource};
use yardlog_store::Place;
use yardlog_store::git::YardGit;

use super::shipped;
use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::Runner;
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, found};

pub const SCHEMA: &str = "loft-yard-assembly-size/1";
const SIZED: &str = "sized";

#[derive(Args)]
pub struct SizeArgs {
    /// The Features the work would add, change or remove, as the agent estimates them from the
    /// specification.
    #[arg(long, value_name = "N")]
    pub features: u32,
    /// The Requirements the work would add, change or remove.
    #[arg(long, value_name = "N")]
    pub requirements: u32,
    /// The criteria the work would add, change or remove.
    #[arg(long, value_name = "N")]
    pub criteria: u32,
    /// The parts of the code the work would touch, by the folders that hold each file: the first
    /// two segments of its path where it lies two folders deep or more, such as `crates/loft-cli`;
    /// the folder at the top where it lies directly in one, such as `schemas`; and the top of the
    /// tree, once, for every file that lies there. `spec/` and `.yard/` are left out.
    #[arg(long, value_name = "N")]
    pub parts: u32,
    /// The tasks the work would take.
    #[arg(long, value_name = "N")]
    pub tasks: u32,
    #[command(flatten)]
    pub agent: Runner,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: &SizeArgs) -> Finished {
    let as_json = args.output.json();
    failure::end(SCHEMA, as_json, attempt(root, args), |_, fields| {
        line(fields)
    })
}

/// The size of the work `args` gives the reach of, by the shipped Assemblies of the repository
/// the agent's working tree, or `dir`, lies in.
fn attempt(dir: &Path, args: &SizeArgs) -> Result<(&'static str, Value), Failure> {
    let caller = Caller::new(&args.agent);
    let dir = found(
        dir,
        args.agent.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let place = Place::locate(&YardGit::default(), &dir)?;
    let known = shipped::known(&place)?;
    let reach = Reach {
        features: args.features,
        requirements: args.requirements,
        criteria: Some(args.criteria),
        parts: args.parts,
        tasks: args.tasks,
    };
    let estimate = sizing::size(reach, &known);
    let mut fields = sized(reach, &estimate);
    fields["tree"] = json!(place.tree.display().to_string());
    fields["commonDir"] = json!(place.common_dir.display().to_string());
    Ok((SIZED, fields))
}

/// The result's fields of `estimate`, the size of the work whose reach is `reach`.
fn sized(reach: Reach, estimate: &Estimate<'_>) -> Value {
    let compared: Vec<Value> = (estimate.compared.iter())
        .map(|assembly| {
            json!({
                "key": assembly.key.to_string(),
                "name": assembly.name,
                "reach": reach_json(assembly.reach),
                "days": assembly.days,
                "size": sizing::of_days(assembly.days).as_str(),
            })
        })
        .collect();
    let bounds: Vec<Value> = (BOUNDS.iter())
        .map(|bounds| {
            let mut fields = reach_json(bounds.reach);
            fields["size"] = json!(bounds.size.as_str());
            fields["days"] = json!(bounds.days);
            fields
        })
        .collect();
    json!({
        "size": estimate.size.as_str(),
        "source": estimate.source.as_str(),
        "reach": reach_json(reach),
        "reachSize": estimate.reach_size.as_str(),
        "compared": compared,
        "bounds": bounds,
    })
}

/// The line a person reads of the size the result `fields` gives.
fn line(fields: &Value) -> String {
    let text = |name: &str| fields[name].as_str().unwrap_or_default().to_owned();
    let (size, reach_size) = (text("size"), text("reachSize"));
    let compared = fields["compared"].as_array().map_or(0, Vec::len);
    let like = format!("of the repository whose reach gives {reach_size}");
    if text("source") == SizeSource::History.as_str() {
        format!(
            "The work is {size}, from history: the median days from start to merge of the \
             {compared} shipped Assemblies {like} fall in {size}; its reach alone gives \
             {reach_size}."
        )
    } else {
        let known = match compared {
            1 => format!("1 shipped Assembly {like} is known"),
            _ => format!("{compared} shipped Assemblies {like} are known"),
        };
        format!("The work is {size}, from its reach: {known}, fewer than {HISTORY}.")
    }
}
