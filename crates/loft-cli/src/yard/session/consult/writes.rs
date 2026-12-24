//! A shell call's class for task steps. Explicit targets are used only if comparison is unavailable.
use super::commits::subcommand;
use super::readers::{Here, is_reader, redirection, simple};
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

/// A literal output attached to its operator or in the next word. An escaped operator
/// still has its backslash, and a quoted one is part of an argument.
fn outputs(words: &[Word], inside: &impl Fn(&str) -> bool) -> bool {
    words.iter().enumerate().any(|(i, word)| {
        if word.quoted {
            return false;
        }
        let Some((">" | ">>", tail)) = redirection(&word.text) else {
            return false;
        };
        if tail.is_empty() {
            words.get(i + 1).is_some_and(|next| inside(&next.text))
        } else {
            inside(tail)
        }
    })
}

/// The common forms of in-place sed, including BSD's separate empty suffix.
fn in_place(args: &[&Word], inside: &impl Fn(&str) -> bool) -> bool {
    let mut editing = false;
    let mut script = false;
    let mut args = args.iter().map(|arg| arg.text.as_str()).peekable();
    while let Some(arg) = args.next() {
        match arg {
            "-i" => {
                editing = true;
                args.next_if_eq(&"");
            }
            "-e" | "-f" | "--expression" | "--file" => script = args.next().is_some(),
            "-E" | "-n" | "-r" => {}
            option
                if option.starts_with("-i")
                    || option == "--in-place"
                    || option.starts_with("--in-place=") =>
            {
                editing = true;
            }
            option if option.starts_with('-') => return false,
            _ if !script => script = true,
            path => return editing && (inside(path) || args.any(inside)),
        }
    }
    false
}

/// Only a class leaves the translator. A check or git operation can interfere with another
/// writer even when it supplies no evidence of an edit itself.
pub fn shell_work(
    commands: &[Vec<Word>],
    dir: &str,
    in_tree: impl Fn(&str, &str) -> bool,
) -> Option<&'static str> {
    let mut here = Here::new(dir);
    let mut compare = false;
    let mut excluded = false;
    let mut explicit = false;
    let mut busy = false;
    for words in commands {
        let inside = |path: &str| {
            !path.is_empty()
                && !path.starts_with(['&', '~', '-'])
                && !path.contains(['$', '`', '*', '?', '[', '>', '<'])
                && !here.dir.contains(['$', '`', '*', '?', '['])
                && path != "/dev/null"
                && !path.eq_ignore_ascii_case("nul")
                && in_tree(path, &here.dir)
        };
        explicit |= outputs(words, &inside);
        let Some(call) = simple(words) else { continue };
        let name = call.program;
        let args = &call.args;
        match name {
            "tee" => explicit |= args.iter().any(|arg| inside(&arg.text)),
            "sed" => explicit |= in_place(args, &inside),
            "git" => {
                if let Some((sub, _, _)) = subcommand(args, &here.dir) {
                    compare |= sub == "apply";
                    excluded |= matches!(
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
                    );
                }
            }
            _ if here.moves(name, args) || is_reader(name) => {}
            "echo" | "printf" | "pwd" | "test" | "[" | "true" | "false" | ":" => {}
            "loft" => busy = true,
            _ if checker(name).is_some() => busy = true,
            _ => compare = true,
        }
    }
    match (excluded, explicit, compare) {
        (true, true, _) => Some("explicit"),
        (true, false, _) => Some("busy"),
        (_, true, _) => Some("write"),
        (_, _, true) => Some("compare"),
        _ => busy.then_some("busy"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yard::session::consult::{Class, class_of, commands_of};
    fn work(line: &str) -> Option<&'static str> {
        shell_work(&commands_of(line), "/tree", |path, dir| {
            class_of(path, dir, &["/tree".to_owned()]) != Class::Other
        })
    }

    #[test]
    fn only_a_potential_writer_calls_for_comparison() {
        for line in [
            "cat a | grep b",
            "echo hello && pwd",
            "printf hello >&2",
            "cd src && ls",
            "git diff -- src",
            "sed -n '1p' file",
        ] {
            assert_eq!(work(line), None, "{line}");
        }
        for line in ["cargo fmt", "cargo test", "loft check", "npm run build"] {
            assert_eq!(work(line), Some("busy"), "{line}");
        }
        for line in [
            "git apply patch",
            "python3 - <<'PY'\nprint(2)\nPY\ncargo fmt && cargo test",
        ] {
            assert_eq!(work(line), Some("compare"), "{line}");
        }
    }

    #[test]
    fn git_operations_that_rewrite_the_tree_leave_only_explicit_writes() {
        for op in [
            "commit",
            "checkout",
            "switch",
            "merge",
            "rebase",
            "reset",
            "restore",
            "stash",
            "pull",
            "cherry-pick",
            "revert",
            "am",
        ] {
            assert_eq!(
                work(&format!("python edit.py && git -C src {op}")),
                Some("busy")
            );
            assert_eq!(work(&format!("cat > file && git {op}")), Some("explicit"));
        }
    }

    #[test]
    fn explicit_shell_writes_require_a_literal_target_in_the_tree() {
        for line in [
            "sed -i 's/a/b/' src/a",
            "sed -i '' -e 's/a/b/' a",
            "cat | tee -a file",
            "cat >>log",
            "cat > 'a file' <<EOF\nx\nEOF",
            "cd src && cat > ../x",
        ] {
            assert_eq!(work(line), Some("write"), "{line}");
        }
        for line in [
            "cat 2>/dev/null",
            "cat > /dev/null",
            "cat >&2",
            "cat 2>&1",
            "cat '>' file",
            r"cat \> file",
            "cat <<EOF\nsed -i x file > file\nEOF",
            "cat > ../out",
            "cat > $FILE",
            "tee /tmp/out",
            "cd .. && cat > file",
            "cd $HOME && cat > file",
            "cd && echo > file",
            "cat > /dev/null 2>&1",
            "cat > NuL",
            "cat 2>& 1",
            "cat > >(head)",
            "cat 2> >(grep error)",
            "sed 's/-i/b/' a",
            "cat > .yard/file",
        ] {
            assert_eq!(work(line), None, "{line}");
        }
    }
}
