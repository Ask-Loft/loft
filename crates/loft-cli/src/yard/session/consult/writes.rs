//! A shell call's class for task steps. Explicit targets are used only if comparison is unavailable.
use super::commits::subcommand;
use super::readers::{Here, is_reader, simple};
use super::words::Word;

/// The build and test programs whose run is a check, by the name of their file.
const CHECKERS: &[&str] = &[
    "ant",
    "bazel",
    "biome",
    "black",
    "bun",
    "cargo",
    "cmake",
    "ctest",
    "cypress",
    "deno",
    "dotnet",
    "eslint",
    "go",
    "gradle",
    "gradlew",
    "jest",
    "just",
    "make",
    "mocha",
    "mvn",
    "mvnw",
    "mypy",
    "ninja",
    "npm",
    "npx",
    "nox",
    "nx",
    "phpunit",
    "playwright",
    "pnpm",
    "prettier",
    "pytest",
    "rake",
    "rspec",
    "ruff",
    "sbt",
    "swift",
    "tox",
    "tsc",
    "turbo",
    "vitest",
    "xcodebuild",
    "yarn",
];

/// The program `program` runs, where it is one that checks: a path's last part.
pub fn checker(program: &str) -> Option<&str> {
    let name = program.rsplit('/').next().unwrap_or(program);
    CHECKERS.contains(&name).then_some(name)
}

/// The operands of a common in-place sed invocation, including BSD's empty suffix.
/// Unfamiliar options can still call for a comparison.
fn sed_files<'a>(mut args: &'a [&Word]) -> &'a [&'a Word] {
    let mut editing = false;
    let mut script = false;
    while let Some((word, rest)) = args.split_first() {
        let name = word.text.as_str();
        match name {
            "-i" if rest.first().is_some_and(|w| w.text.is_empty()) => {
                editing = true;
                args = &rest[1..];
                continue;
            }
            "-e" | "-f" | "--expression" | "--file" if !rest.is_empty() => {
                script = true;
                args = &rest[1..];
                continue;
            }
            "-E" | "-n" | "-r" => {}
            option
                if option.starts_with("-i")
                    || option == "--in-place"
                    || option.starts_with("--in-place=") =>
            {
                editing = true;
            }
            option if option.starts_with('-') => return &[],
            _ if !script => script = true,
            _ if editing => return args,
            _ => return &[],
        }
        args = rest;
    }
    &[]
}

/// A second operand of uniq names its output, after option arguments.
fn uniq_output(args: &[&Word]) -> bool {
    let mut rest = args.iter().map(|word| word.text.as_str());
    let mut files = 0;
    while let Some(arg) = rest.next() {
        match arg {
            "-f" | "-s" | "-w" => {
                rest.next();
            }
            "--" => return rest.count() + files >= 2,
            flag if flag.starts_with('-') && flag != "-" => {}
            _ => files += 1,
        }
    }
    files >= 2
}

/// A program that usually reads can instead write output or run another command.
fn may_write(program: &str, args: &[&Word]) -> bool {
    if program == "uniq" {
        return uniq_output(args);
    }
    args.iter().any(|arg| {
        let option = arg.text.as_str();
        match program {
            "find" => matches!(
                option,
                "-exec"
                    | "-execdir"
                    | "-ok"
                    | "-okdir"
                    | "-delete"
                    | "-fprint"
                    | "-fprint0"
                    | "-fprintf"
                    | "-fls"
            ),
            "sort" => {
                option.starts_with("--output")
                    || option
                        .strip_prefix('-')
                        .is_some_and(|flags| !flags.starts_with('-') && flags.contains('o'))
            }
            "awk" if option.contains('>') => true,
            "sed"
                if option.starts_with("w ") || option.contains("/w ") || option.contains(";w ") =>
            {
                true
            }
            "sed" | "yq" | "awk" => {
                option == "--in-place"
                    || option.starts_with("--in-place=")
                    || option
                        .strip_prefix('-')
                        .is_some_and(|flags| !flags.starts_with('-') && flags.contains('i'))
            }
            _ => false,
        }
    })
}

/// Skip the common wrappers whose following program does the work.
fn unwrapped<'a>(mut name: &'a str, mut args: &'a [&'a Word]) -> (&'a str, &'a [&'a Word]) {
    while let Some(first) = args.first() {
        let arg = first.text.as_str();
        let skip = match name {
            "env" if !arg.starts_with('-') => args
                .iter()
                .take_while(|word| super::words::assignment(&word.text).is_some())
                .count(),
            "timeout" if arg.starts_with(|c: char| c.is_ascii_digit()) => 1,
            "nice" if arg == "-n" => 2,
            "time" if arg == "-p" => 1,
            "time" | "nice" | "command" if !arg.starts_with('-') => 0,
            _ => break,
        };
        let Some((program, rest)) = args.get(skip..).and_then(|words| words.split_first()) else {
            break;
        };
        name = program.text.rsplit('/').next().unwrap_or_default();
        args = rest;
    }
    (name, args)
}

/// Peel control words that introduce a command. A for header names no program.
fn command(mut words: &[Word]) -> &[Word] {
    while let Some((word, rest)) = words.split_first() {
        if word.quoted {
            break;
        }
        match word.text.as_str() {
            "!" | "if" | "then" | "elif" | "else" | "while" | "until" | "do" => words = rest,
            "fi" | "done" | "for" => return &[],
            _ => break,
        }
    }
    words
}

/// Keep the checker name under a wrapper even when an output redirection
/// makes the call an edit candidate. No wrapper arguments are reported.
pub fn programs(commands: &[Vec<Word>]) -> Vec<String> {
    let mut names = super::words::programs(commands);
    for words in commands {
        let body = command(words);
        let Some(call) = simple(body) else { continue };
        let (program, _) = unwrapped(call.program, &call.args);
        if (body.len() != words.len() || program != call.program)
            && checker(program).is_some()
            && !names.iter().any(|name| name == program)
        {
            names.push(program.to_owned());
        }
    }
    names
}

fn git_writes<'a>(sub: &str, mut args: impl Iterator<Item = &'a str>) -> bool {
    matches!(sub, "apply" | "format-patch")
        || args.any(|option| {
            option == "--output"
                || option.starts_with("--output=")
                || (sub == "archive" && option.starts_with("-o"))
        })
}

/// Git operations that move HEAD or can rewrite files as a side effect.
fn rewrites_tree(sub: &str) -> bool {
    matches!(
        sub,
        "commit"
            | "checkout"
            | "switch"
            | "merge"
            | "rebase"
            | "reset"
            | "restore"
            | "stash"
            | "pull"
            | "cherry-pick"
            | "revert"
            | "am"
    )
}

/// What the translator can establish about a literal output.
pub enum Target {
    Local,
    Served,
    Outside,
}

/// Only a class leaves the translator. A check or git operation can interfere with another
/// writer even when it supplies no evidence of an edit itself.
pub fn shell_work(
    commands: &[Vec<Word>],
    dir: &str,
    in_tree: impl Fn(&str, &str) -> Target,
) -> Option<&'static str> {
    let mut here = Here::new(dir);
    let mut compare = false;
    let mut excluded = false;
    let mut explicit = false;
    let mut passive = None;
    for words in commands {
        let mut target = |word: &Word, path: &str| {
            if path.is_empty()
                || path.starts_with(['&', '-'])
                || path.contains(['>', '<'])
                || path == "/dev/null"
                || path.eq_ignore_ascii_case("nul")
            {
                return;
            }
            if word.expands() || here.expands() {
                compare = true;
            } else {
                match in_tree(path, &here.dir) {
                    Target::Local => explicit = true,
                    Target::Served => compare = true,
                    Target::Outside => (),
                }
            }
        };
        for (i, word) in words.iter().enumerate() {
            let Some((_, tail)) = word.output() else {
                continue;
            };
            if !tail.is_empty() {
                target(word, tail);
            } else if let Some(next) = words.get(i + 1) {
                target(next, &next.text);
            }
        }
        let body = command(words);
        let Some(call) = simple(body) else { continue };
        let (name, args) = unwrapped(call.program, &call.args);
        let files = match name {
            "tee" => args,
            "sed" => sed_files(args),
            _ => &[],
        };
        for word in files {
            target(word, &word.text);
        }
        match name {
            "command"
                if args
                    .first()
                    .is_some_and(|arg| matches!(arg.text.as_str(), "-v" | "-V")) => {}
            "tee" => {}
            "sed" if !files.is_empty() => {}
            _ if may_write(name, args) => compare = true,
            "git" => {
                if let Some((sub, rest, _)) = subcommand(args, &here.dir) {
                    compare |= git_writes(sub, rest);
                    excluded |= rewrites_tree(sub);
                }
            }
            _ if here.moves(name, args) || is_reader(name) => {}
            "set" | "export" | "sleep" | "echo" | "printf" | "pwd" | "test" | "[" | "[["
            | "true" | "false" | "exit" | ":" => {}
            "loft" => {
                passive.get_or_insert("busy");
            }
            _ if checker(name).is_some() => passive = Some("check"),
            _ => compare = true,
        }
    }
    match (excluded, explicit, compare) {
        (true, true, _) => Some("explicit"),
        (true, false, _) => Some("busy"),
        (_, true, _) => Some("write"),
        (_, _, true) => Some("compare"),
        _ => passive,
    }
}

#[cfg(test)]
mod tests;
