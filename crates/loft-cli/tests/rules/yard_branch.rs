//! `--branch` beside `--tree`: the rule every `loft yard` command that acts on a branch's Yard Log
//! follows (the Feature "Follow the work into another worktree"). Such a command is known by its
//! `--tree`, so that one added later is held to the rule too.

use std::fs;

use crate::common::commands::COMMANDS;
use crate::common::help::help;
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, Yard, document};

/// The commands whose `--tree` comes with no such `--branch`: `published` names the branch merged
/// with its own, and `serve` registers a tree and acts on no branch's Yard Log.
const APART: [&str; 2] = ["published", "serve"];

/// The branch the refused commands name, which the worktree is not on.
const OTHER: &str = "feat/other";

/// The arguments after `yard`, and the schema, of each `loft yard` command that takes `--tree`.
fn acting_on_a_tree() -> Vec<(&'static [&'static str], &'static str)> {
    let found: Vec<_> = COMMANDS
        .into_iter()
        .filter(|(_, args, ..)| args[0] == "yard" && !APART.contains(&args[1]))
        .filter(|(_, args, ..)| help(args).contains("--tree <DIR>"))
        .map(|(_, args, _, schema)| (&args[1..], schema.strip_prefix("yard-").unwrap()))
        .collect();
    assert!(!found.is_empty(), "no command takes `--tree`");
    found
}

#[test]
fn each_yard_command_given_another_branch_is_refused_naming_both_and_writes_no_file() {
    let mut yard = Yard::new();
    // With no page server and none to start, a page command that missed the check starts none.
    yard.run(&["stop"]);
    yard.write("s1", ASK, &[]);
    let trees = yard.scratch.home().join(".yard/session-trees.json");
    let state = || {
        let log = snapshot(&yard.scratch.0.join(".yard"));
        (log, fs::read(&trees).unwrap())
    };
    let before = state();
    let top = yard.scratch.0.canonicalize().unwrap();
    let commands = acting_on_a_tree();
    let detached = yard.git.clone().detached();
    for (git, on) in [(yard.git.clone(), BRANCH), (detached, "a detached HEAD")] {
        yard.git = git;
        for &(args, schema) in &commands {
            let output = yard.run(&[args, &["--branch", OTHER]].concat());
            assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
            let refused = document(schema, &output);
            let errors = refused["errors"].as_array().unwrap();
            assert_eq!(errors.len(), 1, "{args:?}: {refused}");
            assert_eq!(errors[0]["kind"], "branch", "{args:?}: {refused}");
            let message = errors[0]["message"].as_str().unwrap();
            for named in [top.to_str().unwrap(), on, OTHER] {
                assert!(message.contains(named), "{args:?}: {message}");
            }
            assert!(state() == before, "{args:?}: a file changed");
        }
    }
}
