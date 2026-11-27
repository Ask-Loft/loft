//! The `git commit` a shell command runs (the Feature "Guard each mode"): whether a simple
//! command commits, with `--all` or not, and in which directory `-C` names, so that a guard can
//! read what the commit would hold before it runs.

use super::words::{Word, assignments};

/// A `git commit` a shell command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// Whether it stages the tracked files changed, with `-a` or `--all`.
    pub all: bool,
    /// The directory `-C` names, where one does, as the command writes it.
    pub directory: Option<String>,
}

/// The short options of `git commit` that take the word after them, or the rest of their own.
const TAKES_ARGUMENT: &str = "mFcCt";

/// Each `git commit` the simple commands run, in the order they run.
pub fn git_commits(commands: &[Vec<Word>]) -> Vec<Commit> {
    commands.iter().filter_map(|words| commit(words)).collect()
}

fn commit(words: &[Word]) -> Option<Commit> {
    let mut rest = words[assignments(words)..].iter();
    let program = rest.next()?;
    if program.quoted || !(program.text == "git" || program.text.ends_with("/git")) {
        return None;
    }
    let mut directory = None;
    loop {
        let word = rest.next()?;
        match word.text.as_str() {
            "-C" => directory = Some(rest.next()?.text.clone()),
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
    Some(Commit { all, directory })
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
    use super::{Commit, git_commits};
    use crate::yard::consult::commands_of;

    fn commits(command: &str) -> Vec<Commit> {
        git_commits(&commands_of(command))
    }

    fn plain(all: bool) -> Commit {
        Commit {
            all,
            directory: None,
        }
    }

    #[test]
    fn a_git_commit_is_found_with_all_or_without() {
        assert_eq!(commits("git commit -m 'spec: x'"), [plain(false)]);
        assert_eq!(commits("git commit -am 'x'"), [plain(true)]);
        assert_eq!(commits("git commit --all -m x"), [plain(true)]);
        assert_eq!(commits("git commit -a"), [plain(true)]);
        assert_eq!(commits("git commit -ma"), [plain(false)]);
        assert_eq!(commits("git commit --amend --no-edit"), [plain(false)]);
        assert_eq!(commits("git commit -m '-a'"), [plain(false)]);
    }

    #[test]
    fn a_commit_is_found_through_options_assignments_and_other_commands() {
        let directory = Commit {
            all: false,
            directory: Some("../tree".to_owned()),
        };
        assert_eq!(commits("git -C ../tree commit -m x"), [directory]);
        assert_eq!(
            commits("git -c user.name=x --no-pager commit -m x"),
            [plain(false)]
        );
        assert_eq!(
            commits("GIT_AUTHOR_NAME=x /usr/bin/git commit -m x"),
            [plain(false)]
        );
        assert_eq!(commits("git add spec && git commit -m x"), [plain(false)]);
    }

    #[test]
    fn other_git_commands_and_other_programs_commit_nothing() {
        assert_eq!(commits("git status && git log --oneline"), []);
        assert_eq!(commits("echo git commit"), []);
        assert_eq!(commits("'git' commit -m x"), []);
        assert_eq!(commits("git show commit"), []);
    }
}
