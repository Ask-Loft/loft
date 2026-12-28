//! Whether a shell command only reads, so that the pause of an Assembly lets it through (the
//! Feature "Stop and resume an Assembly"): each of its simple commands moves the directory, runs
//! `loft yard read` or `loft yard assembly resume`, or runs by its bare name a program that reads,
//! with no word that writes a file or runs another command. A command that sets a variable, puts
//! in another command's output or redirects its output anywhere but `/dev/null` or another
//! descriptor does more than read, and so does one the guards cannot read in full.

use super::readers::{Simple, discards, redirection, simple};
use super::words::{Word, loft_args};

/// The programs that read, and write no file and run no other command whatever their options.
const READS: &[&str] = &[
    "[", "basename", "cat", "cmp", "cut", "diff", "dirname", "du", "echo", "egrep", "fgrep",
    "grep", "head", "jq", "ls", "nl", "printf", "pwd", "readlink", "realpath", "stat", "tail",
    "test", "tr", "true", "wc", "which",
];

/// `find`'s primaries that delete or write a file or run a command.
const FIND_ACTS: &[&str] = &[
    "-delete", "-exec", "-execdir", "-ok", "-okdir", "-fls", "-fprint", "-fprint0", "-fprintf",
];

/// git's subcommands that read, with any word but one that writes a file or runs a pager.
const GIT_READS: &[&str] = &[
    "blame",
    "cat-file",
    "describe",
    "diff",
    "grep",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "show-ref",
    "status",
];

/// git's subcommands that read only where their first word is one of these, or where they have
/// none at all if the first of these is empty.
const GIT_LISTS: &[(&str, &[&str])] = &[
    ("reflog", &["", "show"]),
    ("stash", &["list", "show"]),
    ("worktree", &["list"]),
    ("tag", &["", "-l", "--list"]),
];

/// git's subcommands that read only where each of their words is one of these.
const GIT_FLAGS: &[(&str, &[&str])] = &[
    (
        "branch",
        &[
            "-a",
            "--all",
            "-r",
            "--remotes",
            "-v",
            "-vv",
            "--verbose",
            "--show-current",
            "--no-color",
        ],
    ),
    ("remote", &["-v", "--verbose"]),
];

/// The commands a pause lets through, by the words `loft` is given before any option's value.
const LET_THROUGH: [&[&str]; 2] = [&["yard", "read"], &["yard", "assembly", "resume"]];

/// Whether each of `commands`, the simple commands of one shell call, only reads; none does where
/// there are none, as where the host gave no command whole.
pub fn only_reads(commands: &[Vec<Word>]) -> bool {
    !commands.is_empty() && commands.iter().all(|all| reads(all))
}

/// Whether the simple command `all` only reads.
fn reads(all: &[Word]) -> bool {
    if all.iter().any(expands) || !redirects_nothing(all) {
        return false;
    }
    if let Some(args) = loft_args(all) {
        return resumes_or_reads(args);
    }
    let Some(Simple { program, args, .. }) = simple(all) else {
        return false;
    };
    // A program named by its path may be any file, and a variable set before it changes it.
    if all.first().is_none_or(|first| first.text != program) {
        return false;
    }
    let words: Vec<&str> = args.iter().map(|word| word.text.as_str()).collect();
    match program {
        "(" | ")" | "cd" => true,
        "find" => !words.iter().any(|word| FIND_ACTS.contains(word)),
        "rg" => !words.iter().any(|word| word.starts_with("--pre")),
        "git" => git_reads(&words),
        program => READS.contains(&program),
    }
}

/// Whether `word` may put in another command's output: it holds a backtick or `$(`, or it is
/// unquoted and ends in the `$` of a `$(`, whose `(` the reader splits into a word of its own.
fn expands(word: &Word) -> bool {
    let text = &word.text;
    text.contains('`') || text.contains("$(") || (!word.quoted && text.ends_with('$'))
}

/// Whether no word of `all` sends output to a file: each that holds `>` redirects it to
/// `/dev/null` or another descriptor, and none is quoted or joined to a word before it.
fn redirects_nothing(all: &[Word]) -> bool {
    let mut words = all.iter();
    while let Some(word) = words.next() {
        if !word.text.contains('>') {
            continue;
        }
        let Some((">" | ">>", attached)) = redirection(&word.text).filter(|_| !word.quoted) else {
            return false;
        };
        let target = if attached.is_empty() {
            words.next().map(|word| word.text.as_str())
        } else {
            Some(attached)
        };
        if !target.is_some_and(discards) {
            return false;
        }
    }
    true
}

/// Whether `loft` given `args` reads Yard Log or resumes the Assembly.
fn resumes_or_reads(args: &[Word]) -> bool {
    let named: Vec<&str> = (args.iter())
        .filter(|word| !word.text.starts_with('-'))
        .map(|word| word.text.as_str())
        .collect();
    LET_THROUGH.iter().any(|through| named.starts_with(through))
}

/// Whether git given `words` only reads: past `-C` and the options that keep the pager off, a
/// subcommand that reads, with no word that writes its output to a file or opens a pager.
fn git_reads(words: &[&str]) -> bool {
    let mut rest = words;
    while let ["-C", _, after @ ..] | ["--no-pager" | "-P" | "--no-optional-locks", after @ ..] =
        rest
    {
        rest = after;
    }
    let Some((subcommand, rest)) = rest.split_first() else {
        return false;
    };
    if subcommand.starts_with('-') || rest.iter().any(|word| writes(word)) {
        return false;
    }
    if GIT_READS.contains(subcommand) {
        return true;
    }
    if let Some((_, first)) = GIT_LISTS.iter().find(|(name, _)| name == subcommand) {
        return first.contains(rest.first().unwrap_or(&""));
    }
    GIT_FLAGS
        .iter()
        .find(|(name, _)| name == subcommand)
        .is_some_and(|(_, flags)| rest.iter().all(|word| flags.contains(word)))
}

/// git's long options that write its output to a file or open its files in a pager, which git
/// also takes by any unambiguous start of their names.
const GIT_WRITES: [&str; 2] = ["--output", "--open-files-in-pager"];

/// Whether git's word `word` writes its output to a file or opens a pager: `-O`, or one of
/// [`GIT_WRITES`], whole, with a value or by a start of its name.
fn writes(word: &str) -> bool {
    let name = word.split_once('=').map_or(word, |(name, _)| name);
    word.starts_with("-O")
        || GIT_WRITES.iter().any(|long| {
            name.starts_with(long) || (name.len() > "--o".len() && long.starts_with(name))
        })
}
