//! The `git commit` a shell command runs (the Feature "Guard each mode"): whether a simple
//! command commits, with `--all` or not, and the directory it commits in, as `cd`, subshells and
//! `-C` move it, so that a guard can read what the commit would hold before it runs, and whether
//! it could not read all of it: an amend, which holds the commit it replaces, and pathspecs read
//! from a file.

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
    /// `--amend`: the commit also holds what the one it replaces held.
    pub amend: bool,
    /// `--pathspec-from-file`: its pathspecs are in a file the guard does not read.
    pub from_file: bool,
}

impl Commit {
    /// Whether the guard reads all the commit would hold before it runs.
    pub const fn read_whole(&self) -> bool {
        !self.amend && !self.from_file
    }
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

/// The option that reads a commit's pathspecs from a file.
const FROM_FILE: &str = "--pathspec-from-file";

/// The first `git commit` the simple commands run from `dir` run, where one does.
pub fn git_commit(commands: &[Vec<Word>], dir: &str) -> Option<Commit> {
    let mut here = Here::new(dir);
    commands.iter().find_map(|all| {
        let Simple { program, args, .. } = simple(all)?;
        if here.moves(program, &args) || program != "git" {
            return None;
        }
        commit(&args, &here.dir)
    })
}

/// The commit `git` `args` makes, run in `here`, where it commits.
fn commit(args: &[&Word], here: &str) -> Option<Commit> {
    let mut rest = args.iter().map(|word| word.text.as_str());
    let mut dir = here.to_owned();
    loop {
        match rest.next()? {
            "-C" => dir = resolve(rest.next()?, &dir)?,
            "-c" => {
                rest.next()?;
            }
            "commit" => break,
            option if option.starts_with('-') => {}
            _ => return None,
        }
    }
    Some(committing(rest, dir))
}

/// The commit in `dir` the words after `commit` make: `--all`, `--include`, the pathspecs,
/// `--amend` and `--pathspec-from-file`, each option's argument passed over.
fn committing<'a>(mut words: impl Iterator<Item = &'a str>, dir: String) -> Commit {
    let mut committing = Committing::default();
    let (mut amend, mut from_file) = (false, false);
    while let Some(word) = words.next() {
        match word {
            "--" => {
                committing
                    .paths
                    .extend(words.by_ref().map(ToOwned::to_owned));
            }
            "--all" => committing.all = true,
            "--include" => committing.include = true,
            "--amend" => amend = true,
            long if LONG_TAKES_ARGUMENT.contains(&long) => {
                from_file |= long == FROM_FILE;
                words.next();
            }
            long if long
                .strip_prefix(FROM_FILE)
                .is_some_and(|rest| rest.starts_with('=')) =>
            {
                from_file = true;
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
        amend,
        from_file,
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
    use crate::yard::consult::commands_of;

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
            amend: false,
            from_file: false,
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
        assert_eq!(commit("git add spec && git commit -m x"), Some(here(false)));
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
    fn an_amend_and_pathspecs_from_a_file_are_commits_the_guard_cannot_read_whole() {
        let amend = commit("git commit --amend --no-edit").expect("a commit");
        assert!(amend.amend && !amend.from_file && !amend.read_whole());
        for command in [
            "git commit --pathspec-from-file paths.txt -m x",
            "git commit --pathspec-from-file=paths.txt -m x",
        ] {
            let from_file = commit(command).expect("a commit");
            assert!(from_file.from_file && !from_file.read_whole(), "{command}");
            assert!(from_file.committing.paths.is_empty(), "{command}");
        }
        assert!(commit("git commit -m '--amend'").unwrap().read_whole());
        assert!(commit("git commit -am x").unwrap().read_whole());
    }
}
