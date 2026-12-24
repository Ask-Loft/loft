//! The subcommands `loft --help`, `loft import --help` and `loft yard --help` list, and the help
//! of every command, which the tests that hold every command to a rule read.

use std::ffi::OsStr;
use std::process::Command;

use super::commands::COMMANDS;

pub fn subcommands() -> Vec<String> {
    listed(&[])
}

/// The sources `loft import` takes, each a subcommand of its own.
pub fn import_sources() -> Vec<String> {
    listed(&["import"])
}

/// The commands `loft yard` takes.
pub fn yard_commands() -> Vec<String> {
    listed(&["yard"])
}

/// The leaf commands of a host's native adapter, `claude` or `codex`.
pub fn yard_host_commands(host: &str) -> Vec<String> {
    listed(&["yard", host])
}

/// The commands `loft skill` lists.
#[cfg(unix)]
pub fn skill_commands() -> Vec<String> {
    listed(&["skill"])
}

fn listed(command: &[&str]) -> Vec<String> {
    commands_in(&help(command))
}

/// The help text of `loft`, of every command beneath it that a help lists, and of every command
/// `COMMANDS` runs, hidden ones included, by the command and the arguments it was asked with.
pub fn every_help() -> Vec<(String, String)> {
    let mut pending = vec![Vec::<String>::new()];
    let mut helps = Vec::new();
    while let Some(command) = pending.pop() {
        let text = help(&command);
        for name in commands_in(&text) {
            pending.push(command.iter().cloned().chain([name]).collect());
        }
        helps.push((shown(&command), text));
    }
    for (_, args, ..) in COMMANDS {
        helps.push((shown(args), help(args)));
    }
    helps
}

/// `command` as a person types it, after `loft`.
fn shown<S: AsRef<str>>(command: &[S]) -> String {
    std::iter::once("loft")
        .chain(command.iter().map(AsRef::as_ref))
        .collect::<Vec<_>>()
        .join(" ")
}

/// What `loft <command> --help` prints.
pub fn help<S: AsRef<OsStr>>(command: &[S]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_loft"))
        .args(command)
        .arg("--help")
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let shown = shown(
        &command
            .iter()
            .map(|word| word.as_ref().to_string_lossy())
            .collect::<Vec<_>>(),
    );
    assert!(
        output.status.success() && !text.is_empty(),
        "{shown} --help failed"
    );
    text
}

/// The commands a help lists under `Commands:`, without `help`.
fn commands_in(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_owned)
        .collect()
}
