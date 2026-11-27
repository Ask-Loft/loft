//! The `git commit` a shell command runs (the Feature "Guard each mode"): whether a simple
//! command commits, with `--all` or not, and the directory it commits in, as `cd`, subshells and
//! `-C` move it, so that a guard can read what the commit would hold before it runs.

use super::paths::resolve;
use super::readers::{Here, Simple, simple};
use super::words::Word;

/// A `git commit` a shell command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// Whether it stages the tracked files changed, with `-a` or `--all`.
    pub all: bool,
    /// The directory it commits in.
    pub dir: String,
}

/// The short options of `git commit` that take the word after them, or the rest of their own.
const TAKES_ARGUMENT: &str = "mFcCt";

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
    let mut rest = args.iter();
    let mut dir = here.to_owned();
    loop {
        let word = rest.next()?;
        match word.text.as_str() {
            "-C" => dir = resolve(&rest.next()?.text, &dir)?,
            "-c" => {
                rest.next()?;
            }
            "commit" if !word.quoted => break,
            option if option.starts_with('-') => {}
            _ => return None,
        }
    }
    let all = rest
        .filter(|word| !word.quoted)
        .any(|word| stages_all(&word.text));
    Some(Commit { all, dir })
}

/// Whether the option `word` is `--all`, or a cluster of short options that holds `a` before any
/// option that takes an argument.
fn stages_all(word: &str) -> bool {
    if word == "--all" {
        return true;
    }
    let Some(cluster) = word
        .strip_prefix('-')
        .filter(|cluster| !cluster.starts_with('-'))
    else {
        return false;
    };
    for option in cluster.chars() {
        if option == 'a' {
            return true;
        }
        if TAKES_ARGUMENT.contains(option) {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{Commit, git_commit};
    use crate::yard::consult::commands_of;

    fn commit(command: &str) -> Option<Commit> {
        git_commit(&commands_of(command), "/work/tree")
    }

    fn at(dir: &str, all: bool) -> Commit {
        Commit {
            all,
            dir: dir.to_owned(),
        }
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
        assert_eq!(commit("git commit --amend --no-edit"), Some(here(false)));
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
}
