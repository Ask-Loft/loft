//! Where a shell command acts, by its words alone (the Feature "Stop and resume an Assembly"):
//! the directory each of its simple commands runs in, as `cd`, subshells and git's `-C` move it,
//! and each path one of its words names that may lie outside that directory: one from the root or
//! from `~`, or one that climbs out with `..`. A command whose words the shell expands acts at a
//! place no tree holds, and so does one that names a path from `~`, since no word shows where
//! either leads.

use super::commits::subcommand;
use super::paths::resolve;
use super::readers::{Here, OUTSIDE, Simple, redirection, simple};
use super::words::{Word, assignments};

/// Where each simple command of `commands` acts, the commands run from `dir`.
pub fn acts_at(commands: &[Vec<Word>], dir: &str) -> Vec<String> {
    let mut here = Here::new(dir);
    let mut at = Vec::new();
    for all in commands {
        if all.iter().any(expands) {
            at.push(OUTSIDE.to_owned());
            continue;
        }
        let Some(Simple { program, args, .. }) = simple(all) else {
            at.push(here.dir.clone());
            continue;
        };
        if here.moves(program, &args) {
            continue;
        }
        let git = (program == "git").then(|| subcommand(&args, &here.dir));
        let runs = git
            .flatten()
            .map_or_else(|| here.dir.clone(), |(_, _, dir)| dir);
        let words = all.iter().skip(assignments(all) + 1);
        at.extend(words.filter_map(|word| named(word, &runs)));
        at.push(runs);
    }
    at
}

/// Whether the shell puts in what `word` names: a variable's value outside single quotes, or
/// another command's output.
fn expands(word: &Word) -> bool {
    word.text.contains('`') || (!word.literal && word.text.contains('$'))
}

/// The place `word` names from `runs`, where it may lie outside it: the target of a redirection,
/// the value of an option, or the word itself; none for `/dev/null`, a descriptor, or a path
/// within `runs`.
fn named(word: &Word, runs: &str) -> Option<String> {
    let text = word.text.as_str();
    let text = (!word.quoted)
        .then(|| redirection(text).map(|(_, target)| target))
        .flatten()
        .unwrap_or(text);
    let text = match text.split_once('=') {
        Some((option, value)) if option.starts_with('-') => value,
        _ => text,
    };
    if text == "/dev/null" || text.starts_with('&') {
        return None;
    }
    let climbs = text.split(['/', '\\']).any(|part| part == "..");
    let rooted = text.starts_with(['/', '\\', '~']) || text.get(1..2) == Some(":");
    (rooted || climbs).then(|| resolve(text, runs).unwrap_or_else(|| OUTSIDE.to_owned()))
}
