//! The `git commit` a shell command runs (the Feature "Guard each mode"): whether a simple
//! command commits, with `--all` or not, and the directory it commits in, as `cd`, subshells and
//! `-C` move it, so that a guard can read what the commit would hold before it runs, and whether
//! its pathspecs are read from a file, it amends the commit checked out or an earlier git command
//! of the call changes the index, which leaves the guard nothing to read before it runs.

use loftspec_store::repository::Committing;

use super::paths::resolve;
use super::readers::{Here, Simple, simple};
use super::words::Word;

/// A `git commit` a shell command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// What it is given that changes what it holds.
    pub committing: Committing,
    /// The directory it commits in.
    pub dir: String,
    /// What it holds cannot be read before it runs: its pathspecs are in a file the guard does
    /// not read (`--pathspec-from-file`), or it rewrites the commit checked out (`--amend`).
    pub unread: bool,
}

/// The short options of `git commit` that take the word after them, or the rest of their own.
const TAKES_ARGUMENT: &str = "mFcCt";
/// The short options of `git commit` that take the rest of their own word, where it has one.
const TAKES_REST: &str = "Su";
/// The long options of `git commit` that take the word after them, or the value after `=`.
const LONG_TAKES_ARGUMENT: [&str; 12] = [
    "--message",
    "--file",
    "--author",
    "--date",
    "--template",
    "--reuse-message",
    "--reedit-message",
    "--fixup",
    "--squash",
    "--cleanup",
    "--trailer",
    FROM_FILE,
];

/// The option that rewrites the commit checked out.
const AMEND: &str = "--amend";

/// The option that reads a commit's pathspecs from a file.
const FROM_FILE: &str = "--pathspec-from-file";

/// The git commands that change the index, and so what a later commit of the same shell call
/// holds.
const CHANGES_INDEX: [&str; 17] = [
    "add",
    "rm",
    "mv",
    "reset",
    "restore",
    "stash",
    "checkout",
    "switch",
    "apply",
    "update-index",
    "read-tree",
    "merge",
    "pull",
    "cherry-pick",
    "revert",
    "rebase",
    "am",
];

/// The first `git commit` the simple commands run from `dir` run, where one does; one that an
/// earlier git command of the call may have changed the index for counts as unread.
pub fn git_commit(commands: &[Vec<Word>], dir: &str) -> Option<Commit> {
    let mut here = Here::new(dir);
    let mut staged = false;
    commands.iter().find_map(|all| {
        let Simple { program, args, .. } = simple(all)?;
        if here.moves(program, &args) || program != "git" {
            return None;
        }
        let (subcommand, mut rest, dir) = subcommand(&args, &here.dir)?;
        if subcommand != "commit" {
            staged |= CHANGES_INDEX.contains(&subcommand);
            return None;
        }
        let mut commit = committing(&mut rest, dir);
        commit.unread |= staged;
        Some(commit)
    })
}

/// The subcommand `git` `args` runs, run in `here`, the words after it, and the directory it
/// runs in.
pub(super) fn subcommand<'a>(
    args: &'a [&'a Word],
    here: &str,
) -> Option<(&'a str, impl Iterator<Item = &'a str>, String)> {
    let mut rest = args.iter().map(|word| word.text.as_str());
    let mut dir = here.to_owned();
    loop {
        match rest.next()? {
            "-C" => dir = resolve(rest.next()?, &dir)?,
            "-c" => {
                rest.next()?;
            }
            option if option.starts_with('-') => {}
            subcommand => return Some((subcommand, rest, dir)),
        }
    }
}

/// The commit in `dir` the words after `commit` make: `--all`, `--include`, the pathspecs and
/// `--pathspec-from-file`, each option's argument passed over.
fn committing<'a>(words: &mut impl Iterator<Item = &'a str>, dir: String) -> Commit {
    let mut committing = Committing::default();
    let mut unread = false;
    while let Some(word) = words.next() {
        match word {
            "--" => {
                committing
                    .paths
                    .extend(words.by_ref().map(ToOwned::to_owned));
            }
            "--all" => committing.all = true,
            "--include" => committing.include = true,
            // git takes an unambiguous abbreviation of a long option: `--am` is `--amend`.
            long if long.len() >= 4 && AMEND.starts_with(long) => unread = true,
            long if LONG_TAKES_ARGUMENT.contains(&long) => {
                unread |= long == FROM_FILE;
                words.next();
            }
            long if long
                .strip_prefix(FROM_FILE)
                .is_some_and(|rest| rest.starts_with('=')) =>
            {
                unread = true;
            }
            long if long.starts_with("--") => {}
            cluster if cluster.len() > 1 && cluster.starts_with('-') => {
                if short_options(&cluster[1..], &mut committing) {
                    words.next();
                }
            }
            path => committing.paths.push(path.to_owned()),
        }
    }
    Commit {
        committing,
        dir,
        unread,
    }
}

/// Reads the cluster of short options `cluster`; gives whether its last option takes the word
/// after it.
fn short_options(cluster: &str, committing: &mut Committing) -> bool {
    for (at, option) in cluster.char_indices() {
        match option {
            'a' => committing.all = true,
            'i' => committing.include = true,
            _ if TAKES_ARGUMENT.contains(option) => return at + 1 == cluster.len(),
            _ if TAKES_REST.contains(option) => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use loftspec_store::repository::Committing;

    use super::{Commit, git_commit};
    use crate::yard::session::consult::commands_of;

    fn commit(command: &str) -> Option<Commit> {
        git_commit(&commands_of(command), "/work/tree")
    }

    fn at(dir: &str, all: bool) -> Commit {
        Commit {
            committing: Committing {
                all,
                ..Committing::default()
            },
            dir: dir.to_owned(),
            unread: false,
        }
    }

    fn given(command: &str) -> (bool, bool, Vec<String>) {
        let committing = commit(command).expect("a commit").committing;
        (committing.all, committing.include, committing.paths)
    }

    fn paths(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    fn here(all: bool) -> Commit {
        at("/work/tree", all)
    }

    #[test]
    fn a_git_commit_is_found_with_all_or_without() {
        assert_eq!(commit("git commit -m 'spec: x'"), Some(here(false)));
        assert_eq!(commit("git commit -am 'x'"), Some(here(true)));
        assert_eq!(commit("git commit --all -m x"), Some(here(true)));
        assert_eq!(commit("git commit -a"), Some(here(true)));
        assert_eq!(commit("git commit -ma"), Some(here(false)));
        assert_eq!(commit("git commit -m '-a'"), Some(here(false)));
    }

    #[test]
    fn a_commit_is_found_through_options_assignments_and_other_commands() {
        assert_eq!(
            commit("git -c user.name=x --no-pager commit -m x"),
            Some(here(false))
        );
        assert_eq!(
            commit("GIT_AUTHOR_NAME=x /usr/bin/git commit -m x"),
            Some(here(false))
        );
    }

    #[test]
    fn a_commit_runs_in_the_directory_cd_subshells_and_dash_c_move_it_to() {
        assert_eq!(
            commit("git -C ../other commit -m x"),
            Some(at("/work/other", false))
        );
        assert_eq!(
            commit("cd sub && git commit -m x"),
            Some(at("/work/tree/sub", false))
        );
        assert_eq!(
            commit("(cd sub && true) && git commit -m x"),
            Some(here(false))
        );
        assert_eq!(
            commit("cd /elsewhere && git -C repo commit -am x"),
            Some(at("/elsewhere/repo", true))
        );
    }

    #[test]
    fn other_git_commands_and_other_programs_commit_nothing() {
        assert_eq!(commit("git status && git log --oneline"), None);
        assert_eq!(commit("echo git commit"), None);
        assert_eq!(commit("git show commit"), None);
    }

    #[test]
    fn a_commit_s_pathspecs_and_include_are_read_past_each_option_s_argument() {
        assert_eq!(
            given("git commit -m 'x' spec/a.yaml src/b.rs"),
            (false, false, paths(&["spec/a.yaml", "src/b.rs"]))
        );
        assert_eq!(
            given("git commit -i --author me -- spec/a.yaml"),
            (false, true, paths(&["spec/a.yaml"]))
        );
        assert_eq!(
            given("git commit --include --message=x src -m y"),
            (false, true, paths(&["src"]))
        );
        assert_eq!(
            given("git commit -am x --date now"),
            (true, false, Vec::new())
        );
        assert_eq!(
            given("git commit -mx spec -- -odd"),
            (false, false, paths(&["spec", "-odd"]))
        );
    }

    #[test]
    fn a_commit_after_a_git_command_that_changes_the_index_is_unread() {
        for command in [
            "git add spec && git commit -m x",
            "git reset -q src && git commit -m x",
            "git -C .. stash; git commit -m x",
            "git restore --staged src && cd sub && git commit -m x",
        ] {
            assert!(commit(command).expect("a commit").unread, "{command}");
        }
        for command in [
            "git status && git commit -m x",
            "cargo test && git commit -m x",
        ] {
            assert!(!commit(command).expect("a commit").unread, "{command}");
        }
    }

    #[test]
    fn pathspecs_read_from_a_file_and_an_amend_leave_the_guard_nothing_to_read_before_it_runs() {
        for amend in ["--amend", "--amen", "--am"] {
            let command = format!("git commit {amend} --no-edit");
            assert!(commit(&command).expect("a commit").unread, "{command}");
        }
        assert!(!commit("git commit -m x").expect("a commit").unread);
        for command in [
            "git commit --pathspec-from-file paths.txt -m x",
            "git commit --pathspec-from-file=paths.txt -m x",
        ] {
            let from_file = commit(command).expect("a commit");
            assert!(from_file.unread, "{command}");
            assert!(from_file.committing.paths.is_empty(), "{command}");
        }
        assert!(
            !commit("git commit -m '--pathspec-from-file=x'")
                .unwrap()
                .unread
        );
    }
}
