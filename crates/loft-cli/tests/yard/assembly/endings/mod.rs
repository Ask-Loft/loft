//! How an Assembly ends a cycle or ends for good: sent back to an earlier station, shipped
//! through its pull request or by a merge the base branch shows, dropped for the person's reason,
//! and kept from the base branch once dropped.

mod back;
mod check;
mod drop;
mod labels;
mod seen;
mod ship;
mod under_lock;

use std::process::Output;

use serde_json::Value;
use software_plant::GitScenario;

use super::{approve, gated, moving, planned, prove, specified, specifying};
use crate::common::yard::{Yard, document};

/// An Assembly whose spec the person approved, at Build.
pub fn building() -> Yard {
    let yard = specifying(Yard::with_spec());
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    yard
}

/// An Assembly at QA that declares no check, its plan approved.
pub fn at_qa() -> Yard {
    let yard = planned(Yard::with_spec());
    let moved = yard.write("s1", &moving("build", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// An Assembly whose ship request, `ship-request`, the person approved, its agent at Ship.
pub fn approved_to_ship() -> Yard {
    let yard = at_qa();
    prove(&yard);
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-request");
    let moved = yard.write("s1", &moving("qa", "ship"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// Runs `loft yard assembly pr` as session `s1`'s main agent for pull request 7 in `state`, with
/// `extra` arguments, and with the commit pushed where it is open and they give none.
pub fn pr(yard: &Yard, state: &str, extra: &[&str]) -> (Output, Value) {
    let mut args = vec!["--number", "7", "--state", state];
    args.extend_from_slice(&["--url", "https://forge.example/shelf/pull/7"]);
    if state == "open" && !extra.contains(&"--commit") {
        args.extend_from_slice(&["--commit", "c7c7c7c"]);
    }
    args.extend_from_slice(extra);
    recorded(yard, &args)
}

/// Runs `loft yard assembly pr` as session `s1`'s main agent with `args`.
pub fn recorded(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let all = [&["assembly", "pr", "--session", "s1"], args].concat();
    let output = yard.run(&all);
    let recorded = document("assembly-pr", &output);
    (output, recorded)
}

/// Runs `loft yard close` as session `s1`'s main agent with `--drop` and `extra` arguments.
pub fn dropped(yard: &Yard, extra: &[&str]) -> (Output, Value) {
    let mut args = vec!["close", "--session", "s1", "--drop"];
    args.extend_from_slice(extra);
    let output = yard.run(&args);
    let closed = document("close", &output);
    (output, closed)
}

/// The path of the root of the Yard Log of the branch `yard` is on, relative to the tree.
pub fn root(yard: &Yard) -> String {
    root_of(yard.read("s1", &[])["branch"].as_str().unwrap())
}

/// The path of the root of the Yard Log of `branch`, relative to the tree.
pub fn root_of(branch: &str) -> String {
    format!(".yard/{branch}/yardlog.yaml")
}

/// The last cycle of the Assembly a read gives.
pub fn last_cycle(read: &Value) -> &Value {
    let cycles = read["yardLog"]["assembly"]["cycles"].as_array().unwrap();
    cycles.last().unwrap()
}

/// `git` as it is once the base branch `base` holds the Yard Log whose root is `root`, as a merge
/// that brings `.yard/` in makes it.
pub fn holding_yard_log(git: GitScenario, base: &str, root: &str) -> GitScenario {
    git.holding(base, root, "2222222")
}

/// Makes the base branch of the Assembly in `yard` hold its Yard Log, as a merge that brings
/// `.yard/` in does.
pub fn merged_into_base(yard: &mut Yard) {
    let read = yard.read("s1", &[]);
    let base = read["yardLog"]["base"].as_str().unwrap().to_owned();
    let root = root(yard);
    yard.git = holding_yard_log(yard.git.clone(), &base, &root);
}
