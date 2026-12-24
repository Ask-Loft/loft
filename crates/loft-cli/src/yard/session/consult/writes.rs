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

/// A program that usually reads can instead write output or run another command.
fn may_write(program: &str, args: &[&Word]) -> bool {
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
            "sort" => option.starts_with("-o") || option.starts_with("--output"),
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
    while matches!(name, "timeout" | "time" | "env" | "nice" | "command") {
        let skip = args
            .iter()
            .take_while(|word| {
                word.text.starts_with('-') || (name == "env" && word.text.contains('='))
            })
            .count();
        let skip = skip
            + usize::from(
                name == "timeout"
                    || (name == "nice" && args.first().is_some_and(|w| w.text == "-n")),
            );
        let Some((program, rest)) = args.get(skip..).and_then(|words| words.split_first()) else {
            break;
        };
        name = program.text.rsplit('/').next().unwrap_or_default();
        args = rest;
    }
    (name, args)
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
    let mut passive = None;
    for words in commands {
        let mut target = |word: &Word, path: &str| {
            if path.is_empty()
                || path.starts_with(['&', '-', '~'])
                || path.contains(['>', '<'])
                || path == "/dev/null"
                || path.eq_ignore_ascii_case("nul")
            {
                return;
            }
            if word.expands() || here.expands() {
                compare = true;
            } else if in_tree(path, &here.dir) {
                explicit = true;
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
        let Some(call) = simple(words) else { continue };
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
            "tee" => {}
            "sed" if !files.is_empty() => {}
            _ if may_write(name, args) => compare = true,
            "git" => {
                if let Some((sub, _, _)) = subcommand(args, &here.dir) {
                    compare |= sub == "apply";
                    excluded |= rewrites_tree(sub);
                }
            }
            _ if here.moves(name, args) || is_reader(name) => {}
            "set" | "export" | "sleep" | "echo" | "printf" | "pwd" | "test" | "[" | "true"
            | "false" | ":" => {}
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
        assert_eq!(work("loft check"), Some("busy"));
        for line in ["cargo fmt", "cargo test", "npm run build"] {
            assert_eq!(work(line), Some("check"), "{line}");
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
            "tee /tmp/out",
            "cd .. && cat > file",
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

    #[test]
    fn a_redirection_can_touch_its_operand_or_the_word_before_it() {
        for line in [
            "printf x>out",
            r#"printf x >"a file""#,
            "cat>>file",
            "cat >>'a file'",
        ] {
            assert_eq!(work(line), Some("write"), "{line}");
        }
        for line in ["printf 'x>out'", r"printf x\>out", "cat '>>a file'"] {
            assert_eq!(work(line), None, "{line}");
        }
    }

    #[test]
    fn a_reader_running_another_program_or_writing_an_output_needs_comparison() {
        for line in [
            "find src -type f -exec python3 rewrite.py {} +",
            "sort -o result input",
            "find . -delete",
            "sed -Ei s/a/b/ file",
            "yq -i . file",
            "awk -i inplace 1 file",
        ] {
            assert_eq!(work(line), Some("compare"), "{line}");
        }
    }

    #[test]
    fn expanding_writes_need_comparison_and_quoted_brackets_are_literal() {
        for line in [
            "sed -i s/a/b/ src/*.rs",
            "tee $F",
            "cat > \"$OUT\"",
            "cd $HOME && cat > f",
        ] {
            assert_eq!(work(line), Some("compare"), "{line}");
        }
        assert_eq!(work("cat > 'app/[id]/page.tsx'"), Some("write"));
    }

    #[test]
    fn setup_and_common_wrappers_do_not_make_a_checker_an_edit() {
        for line in [
            "set -e; cargo fmt",
            "timeout 120 cargo fmt",
            "env CI=1 npx prettier --write .",
            "time cargo test",
            "nice cargo test",
        ] {
            assert_eq!(work(line), Some("check"), "{line}");
        }
    }
}
