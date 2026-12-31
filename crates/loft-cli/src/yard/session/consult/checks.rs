//! Whether a shell command runs a declared check of an Assembly, so that the command's exit code
//! is the check's (the Feature "Record an Assembly's checks"): the check's own commands stand in
//! it word for word, with no further arguments, and nothing after them, around them or before
//! them gives the command another exit code. Pure: no command is run.

use super::words::{Joint, Piece, Word, assignments, pieces_of};

/// Whether the shell command `command` runs the check `check` and ends with its exit code. A
/// check of nothing but white space is run by no command.
pub fn runs_check(command: &str, check: &str) -> bool {
    let (pieces, check) = (pieces_of(command), pieces_of(check));
    if check.is_empty() {
        return false;
    }
    (0..pieces.len()).any(|first| {
        let last = first + check.len() - 1;
        stands_at(&pieces, first, &check) && reached(&pieces, first) && decides(&pieces, last)
    })
}

/// Whether the commands of `check` stand in `pieces` from `first` on, joined as `check` joins
/// them.
fn stands_at(pieces: &[Piece], first: usize, check: &[Piece]) -> bool {
    let Some(held) = pieces.get(first..first + check.len()) else {
        return false;
    };
    let last = check.len() - 1;
    (held.iter().zip(check).enumerate()).all(|(at, (held, check))| {
        is_command(&held.words, &check.words) && (at == last || held.joint == check.joint)
    })
}

/// Whether `held` runs the command `check`: the same words, after nothing but `time` and
/// variables set for it, and before nothing but redirections.
fn is_command(held: &[Word], check: &[Word]) -> bool {
    let same = |held: &[Word]| {
        held.len() >= check.len()
            && (held.iter().zip(check)).all(|(held, check)| held.text == check.text)
            && redirects(&held[check.len()..])
    };
    let timed = held.first().is_some_and(|word| word.text == "time");
    let held = if timed && !same(held) {
        &held[1..]
    } else {
        held
    };
    (0..=assignments(held)).any(|set| same(&held[set..]))
}

/// Whether `words` are redirections alone: `>file`, `2>&1`, or an operator and its file.
fn redirects(words: &[Word]) -> bool {
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let operator = word
            .text
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '&');
        let target = operator.trim_start_matches(['<', '>', '&']);
        if target.len() == operator.len() || (target.is_empty() && words.next().is_none()) {
            return false;
        }
    }
    true
}

/// Whether the command at `first` runs where every command before it passes: no `||` leads to
/// it, nor to a subshell it is in, and it is in no `$(…)` or `<(…)`, whose exit code is lost.
fn reached(pieces: &[Piece], first: usize) -> bool {
    let mut at = first;
    while let Some(before) = at.checked_sub(1) {
        let piece = &pieces[before];
        at = match piece.joint {
            // `||` before a pipeline leads to each of its commands.
            Joint::Pipe if piece.is(")") => opening(pieces, before).unwrap_or(0),
            Joint::Pipe => before,
            Joint::None if piece.is("(") => before,
            // What runs as a subshell's own word is no command: its output is the word's.
            Joint::Or | Joint::None => return false,
            Joint::And | Joint::Next | Joint::Clause | Joint::Background => {
                match opening(pieces, at) {
                    Some(open) => open,
                    None => return true,
                }
            }
        };
    }
    true
}

/// Where the subshell that holds the piece `within` opens, or the one `within` closes; none
/// outside every subshell.
fn opening(pieces: &[Piece], within: usize) -> Option<usize> {
    let mut depth = 0_usize;
    (0..within).rev().find(|&at| {
        if pieces[at].is(")") {
            depth += 1;
        } else if pieces[at].is("(") {
            if depth == 0 {
                return true;
            }
            depth -= 1;
        }
        false
    })
}

/// Whether the command, whatever it runs after the piece `last`, ends with that piece's exit
/// code where it is not 0: only commands after `&&` follow it, and a pipe directly after it has
/// `pipefail` set before it.
fn decides(pieces: &[Piece], last: usize) -> bool {
    let mut at = last;
    let mut follows = false;
    loop {
        let rest = pieces.get(at + 1);
        match pieces[at].joint {
            Joint::None | Joint::Next if rest.is_none() => return true,
            Joint::None | Joint::Next if rest.is_some_and(|piece| piece.is(")")) => {
                at += 1;
                follows = false;
            }
            Joint::Pipe if !follows && !pipefail(&pieces[..last]) => return false,
            Joint::And | Joint::Pipe if rest.is_some() => {
                follows |= pieces[at].joint == Joint::And;
                at = closing(pieces, at + 1);
            }
            _ => return false,
        }
    }
}

/// The piece that ends the command or the subshell that starts at `from`, past each `$(…)` in it:
/// the one joined to another, or followed by nothing but the `)` of the subshell around it.
fn closing(pieces: &[Piece], from: usize) -> usize {
    let mut depth = 0_usize;
    (from..pieces.len())
        .find(|&at| {
            if pieces[at].is("(") {
                depth += 1;
            } else if pieces[at].is(")") {
                depth = depth.saturating_sub(1);
            }
            let ended = || pieces.get(at + 1).is_none_or(|piece| piece.is(")"));
            depth == 0 && (pieces[at].joint != Joint::None || ended())
        })
        .unwrap_or(pieces.len() - 1)
}

/// Whether the last `set` of `pieces` that names `pipefail` sets it, as `set -o pipefail` and
/// `set -euo pipefail` do.
fn pipefail(pieces: &[Piece]) -> bool {
    (pieces.iter().rev())
        .filter(|piece| piece.words[0].text == "set")
        .find_map(|piece| {
            let named = (piece.words.iter()).position(|word| word.text == "pipefail")?;
            Some(piece.words[named - 1].text.starts_with('-'))
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::runs_check;

    const CHECK: &str = "cargo nextest run";

    #[track_caller]
    fn ran(commands: &[&str], check: &str) {
        for command in commands {
            assert!(
                runs_check(command, check),
                "`{check}` is not run by: {command}"
            );
        }
    }

    #[track_caller]
    fn not_run(commands: &[&str], check: &str) {
        for command in commands {
            assert!(
                !runs_check(command, check),
                "`{check}` is run by: {command}"
            );
        }
    }

    #[test]
    fn a_check_is_run_by_a_command_that_holds_its_command_line_as_a_command_and_ends_with_it() {
        ran(
            &[
                "cargo nextest run",
                "  cargo   nextest run\n",
                "cargo nextest run;",
                "cd crates && cargo nextest run",
                "cd crates\ncargo nextest run",
                "cd crates; cargo nextest run && echo done",
                "cargo nextest run &&\n  (git add -A; git commit -m done) && git push | cat",
                "cargo \\\n  nextest run",
                "# The tests\ncargo nextest run # all of them",
                "(cargo nextest run)",
                "(cd crates && cargo nextest run) && echo done",
                "cargo build || exit 1; cargo nextest run",
                "cargo build || cargo check && cargo nextest run",
                "yes | cargo nextest run",
                "server & cargo nextest run",
                "echo $(date) && cargo nextest run && echo $(date) passed",
            ],
            CHECK,
        );
        not_run(
            &[
                "cargo nextest",
                "cargo nextest run a_shelf_opens",
                "cargo nextest run --no-run",
                "cargo nextest run-ignored",
                "xcargo nextest run",
                "timeout 5 cargo nextest run",
            ],
            CHECK,
        );
        not_run(&["cargo nextest run", ""], "  ");
    }

    #[test]
    fn variables_set_before_a_check_and_redirections_after_it_are_no_further_arguments() {
        ran(
            &[
                "RUST_LOG=debug CI=1 cargo nextest run",
                "time cargo nextest run",
                "cargo nextest run > /tmp/out.txt 2>&1",
                "cargo nextest run >/tmp/out.txt 2> /dev/null",
                "cargo nextest run &> \"/tmp/the log.txt\"",
                "cargo nextest run < /dev/null",
            ],
            CHECK,
        );
        ran(&["CI=1 npm test", "A=b CI=1 npm test"], "CI=1 npm test");
        not_run(&["npm test"], "CI=1 npm test");
        not_run(&["cargo nextest run > out.txt a_shelf_opens"], CHECK);
        not_run(&["cargo nextest run 2", "cargo nextest run >"], CHECK);
    }

    #[test]
    fn a_check_whose_exit_code_the_command_does_not_end_with_is_not_run_by_it() {
        not_run(
            &[
                "cargo nextest run; echo \"exit: $?\"",
                "cargo nextest run\necho done",
                "cargo nextest run || true",
                "cargo nextest run && echo passed || echo failed",
                "cargo nextest run && echo passed; git status",
                "cargo nextest run &",
                "cargo nextest run && echo passed &",
                "(cargo nextest run; true)",
                "(cargo nextest run) || true",
                "(cargo nextest run); true",
                "! cargo nextest run",
                "if cargo nextest run; then echo passed; fi",
                "echo \"$(cargo nextest run)\"",
                "out=$(cargo nextest run)",
                "diff <(cargo nextest run) expected.txt",
            ],
            CHECK,
        );
    }

    #[test]
    fn a_check_run_only_where_another_command_fails_is_not_run() {
        not_run(
            &[
                "cargo build || cargo nextest run",
                "cargo build || (cd crates && cargo nextest run)",
                "cargo build || yes | cargo nextest run",
                "cargo build || (echo y; echo y) | cargo nextest run",
            ],
            CHECK,
        );
    }

    #[test]
    fn a_piped_check_is_run_only_where_the_command_sets_pipefail_first() {
        not_run(
            &[
                "cargo nextest run | tail -5",
                "cargo nextest run 2>&1 | tee out.txt",
                "cargo nextest run |& tail -5",
                "(cargo nextest run) | tail -5",
                "cargo nextest run | tail -5; set -o pipefail",
                "set -o pipefail; set +o pipefail; cargo nextest run | tail -5",
                "echo pipefail; cargo nextest run | tail -5",
            ],
            CHECK,
        );
        ran(
            &[
                "set -o pipefail; cargo nextest run 2>&1 | tail -5",
                "set -euo pipefail\ncd crates\ncargo nextest run | tee out.txt | tail -5",
                "set -o pipefail && (cargo nextest run) | tail -5 && echo passed",
            ],
            CHECK,
        );
    }

    #[test]
    fn a_command_that_only_writes_a_check_out_runs_none() {
        not_run(
            &[
                "echo 'cargo nextest run'",
                "git commit -m \"Run it with: cargo nextest run\"",
                "git commit -m \"The 5\\\" shelf && cargo nextest run\"",
                "cat <<'EOF' > notes.md\ncargo nextest run\nEOF",
                "echo done # then cargo nextest run",
                "# cargo nextest run",
            ],
            CHECK,
        );
    }

    #[test]
    fn a_check_of_several_commands_is_run_by_a_command_that_joins_them_alike() {
        let check = "cd app && npm test";
        ran(
            &["cd app && npm test", "npm ci && cd app && CI=1 npm test"],
            check,
        );
        not_run(
            &["cd app; npm test", "cd app", "cd app && npm test | tail -5"],
            check,
        );
    }
}
