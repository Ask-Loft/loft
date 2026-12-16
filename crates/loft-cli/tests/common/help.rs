//! The subcommands `loft --help`, `loft import --help` and `loft yard --help` list, and the help
//! of every command, which the tests that hold every command to a rule read.

use std::ffi::OsStr;
use std::process::Command;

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

/// The help text of `loft` and of every command beneath it that a help lists, by its command.
pub fn every_help() -> Vec<(String, String)> {
    let mut pending = vec![Vec::<String>::new()];
    let mut helps = Vec::new();
    while let Some(command) = pending.pop() {
        let text = help(&command);
        for name in commands_in(&text) {
            pending.push(command.iter().cloned().chain([name]).collect());
        }
        let shown = std::iter::once("loft").chain(command.iter().map(String::as_str));
        helps.push((shown.collect::<Vec<_>>().join(" "), text));
    }
    helps
}

/// What `loft <command> --help` prints.
fn help<S: AsRef<OsStr>>(command: &[S]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_loft"))
        .args(command)
        .arg("--help")
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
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
