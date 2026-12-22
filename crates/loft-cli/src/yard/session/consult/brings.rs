//! The `git rebase`, `git merge` and `git pull` a shell command runs (the Feature "Follow the
//! base"): what each brings into the branch, the revisions it names or, naming none, the branch's
//! upstream, and the directory it runs in, as `cd`, subshells and `-C` move it, so that a guard
//! can tell whether it brings an Assembly's base; and what the commands the call runs before it
//! move of what those revisions name, which a guard reads before the call runs: a fetch moves the
//! remote-tracking branches and `FETCH_HEAD`, and a checkout or a switch the branch checked out
//! before, which `-` names as `@{-1}` does. Continuing, skipping or aborting a stopped rebase or
//! merge brings nothing, nor does a rebase that keeps its merge base, or one from the root that
//! names no new base. git's aliases are not read.

use yardlog::guards::Integration;

use super::commits::subcommand;
use super::readers::{Here, Simple, simple};
use super::words::Word;

/// What a rebase, a merge or a pull brings into the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Brought {
    /// The revisions it names, as written: a rebase's new base, a merge's commits.
    Revisions(Vec<String>),
    /// The branch's upstream, which a command that names no revision brings.
    Upstream,
    /// The branches a pull's refspecs name, as the repository it pulls from names them.
    Pulled(Vec<String>),
}

/// A rebase, a merge or a pull a shell command runs, what it brings into the branch checked out in
/// `dir`, and what the commands the call runs before it moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brings {
    pub by: Integration,
    pub brought: Brought,
    pub dir: String,
    pub prior: Prior,
}

/// What the commands a shell call runs before a rebase, a merge or a pull move of what its
/// revisions name, in any repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prior {
    /// What a fetch or a pull fetched, which moves the remote-tracking branches and `FETCH_HEAD`:
    /// the branches its refspecs name, as [`Brought::Pulled`], or, naming none or fetching from
    /// several repositories, those their configuration names, as [`Brought::Upstream`]; none where
    /// none ran.
    pub fetched: Option<Brought>,
    /// Whether a checkout or a switch ran, which moves the branch `@{-1}` names.
    pub switched: bool,
}

impl Prior {
    /// What it is once the git subcommand `subcommand`, given `rest`, ran too.
    fn then(&mut self, subcommand: &str, rest: &[&str]) {
        let fetched = match subcommand {
            "fetch" => fetched(rest),
            "pull" => pulled(rest),
            "remote" if rest.first() == Some(&"update") => Brought::Upstream,
            "checkout" | "switch" => {
                self.switched = true;
                return;
            }
            _ => return,
        };
        self.fetched = Some(match (self.fetched.take(), fetched) {
            (None, fetched) => fetched,
            (Some(Brought::Pulled(mut named)), Brought::Pulled(more)) => {
                named.extend(more);
                Brought::Pulled(named)
            }
            _ => Brought::Upstream,
        });
    }
}

/// The revision git reads `-` as where a rebase or a merge names it: the branch checked out before.
const PREVIOUS: &str = "@{-1}";

/// How a git subcommand takes its options' values: the long options that take the next word
/// unless given one after `=`, and the short ones that take the rest of their cluster, else the
/// next word.
struct Takes {
    long: &'static [&'static str],
    short: &'static str,
}

const REBASE: Takes = Takes {
    long: &[
        "--onto",
        "--strategy",
        "--strategy-option",
        "--exec",
        "--whitespace",
        "--empty",
    ],
    short: "sXxC",
};

const MERGE: Takes = Takes {
    long: &[
        "--strategy",
        "--strategy-option",
        "--message",
        "--file",
        "--into-name",
        "--cleanup",
    ],
    short: "sXmF",
};

const PULL: Takes = Takes {
    long: &[
        "--strategy",
        "--strategy-option",
        "--cleanup",
        "--depth",
        "--deepen",
        "--shallow-since",
        "--shallow-exclude",
        "--negotiation-tip",
        "--refmap",
        "--jobs",
        "--upload-pack",
        "--server-option",
    ],
    short: "sXjo",
};

/// The options that continue, skip or abort a stopped rebase, or show or edit what it does next.
const REBASE_STOPPED: [&str; 6] = [
    "--continue",
    "--skip",
    "--abort",
    "--quit",
    "--edit-todo",
    "--show-current-patch",
];

/// The options that continue or abort a stopped merge.
const MERGE_STOPPED: [&str; 3] = ["--continue", "--abort", "--quit"];

/// Each rebase, merge or pull the simple commands run from `dir` run that brings anything into
/// the branch, with what the commands before it moved.
pub fn brings(commands: &[Vec<Word>], dir: &str) -> Vec<Brings> {
    let mut here = Here::new(dir);
    let mut prior = Prior::default();
    let mut found = Vec::new();
    for all in commands {
        let Some(Simple { program, args, .. }) = simple(all) else {
            continue;
        };
        if here.moves(program, &args) || program != "git" {
            continue;
        }
        let Some((subcommand, rest, dir)) = subcommand(&args, &here.dir) else {
            continue;
        };
        let rest: Vec<&str> = rest.collect();
        let brought = match subcommand {
            "rebase" => rebased(&rest).map(|brought| (Integration::Rebase, brought)),
            "merge" => merged(&rest).map(|brought| (Integration::Merge, brought)),
            "pull" => Some((Integration::Pull, pulled(&rest))),
            _ => None,
        };
        if let Some((by, brought)) = brought {
            let prior = prior.clone();
            found.push(Brings {
                by,
                brought,
                dir,
                prior,
            });
        }
        prior.then(subcommand, &rest);
    }
    found
}

/// What `git rebase` given `rest` brings: the new base `--onto` names, else the upstream it names,
/// else the branch's upstream. Nothing where it continues, skips or aborts a stopped rebase, keeps
/// its merge base, or replays from the root with no new base.
fn rebased(rest: &[&str]) -> Option<Brought> {
    let (operands, long) = read(rest, &REBASE);
    let given = |name: &str| long.iter().any(|(option, _)| *option == name);
    if REBASE_STOPPED.iter().any(|stop| given(stop)) || given("--keep-base") {
        return None;
    }
    if let Some((_, onto)) = long.iter().find(|(option, _)| *option == "--onto") {
        return Some(Brought::Revisions(vec![(*onto)?.to_owned()]));
    }
    if given("--root") {
        return None;
    }
    Some(operands.first().map_or(Brought::Upstream, |upstream| {
        Brought::Revisions(vec![(*upstream).to_owned()])
    }))
}

/// What `git merge` given `rest` brings: the commits it names, else the branch's upstream.
/// Nothing where it continues or aborts a stopped merge.
fn merged(rest: &[&str]) -> Option<Brought> {
    let (operands, long) = read(rest, &MERGE);
    if long
        .iter()
        .any(|(option, _)| MERGE_STOPPED.contains(option))
    {
        return None;
    }
    Some(if operands.is_empty() {
        Brought::Upstream
    } else {
        Brought::Revisions(operands.iter().map(|&operand| operand.to_owned()).collect())
    })
}

/// What `git pull` given `rest` brings: the branches its refspecs name on the repository it names,
/// else the branch's upstream.
fn pulled(rest: &[&str]) -> Brought {
    let (operands, _) = read(rest, &PULL);
    match operands.split_first() {
        Some((_, refspecs)) if !refspecs.is_empty() => {
            Brought::Pulled(refspecs.iter().map(|&refspec| refspec.to_owned()).collect())
        }
        _ => Brought::Upstream,
    }
}

/// What `git fetch` given `rest` fetches: as a pull fetches, but for one that fetches from several
/// repositories, which fetches what their configuration names.
fn fetched(rest: &[&str]) -> Brought {
    let (_, long) = read(rest, &PULL);
    if (long.iter()).any(|(option, _)| ["--all", "--multiple"].contains(option)) {
        return Brought::Upstream;
    }
    pulled(rest)
}

/// A long option, with the value it was given.
type Long<'a> = (&'a str, Option<&'a str>);

/// The operands of a git subcommand's words `rest`, `-` read as the branch checked out before, and
/// its long options, each with the value it takes as `takes` says, each short option's value
/// passed over.
fn read<'a>(rest: &[&'a str], takes: &Takes) -> (Vec<&'a str>, Vec<Long<'a>>) {
    let (mut operands, mut long) = (Vec::new(), Vec::new());
    let mut words = rest.iter().copied();
    let operand = |word: &'a str| if word == "-" { PREVIOUS } else { word };
    while let Some(word) = words.next() {
        match word {
            "--" => operands.extend(words.by_ref().map(operand)),
            option if option.starts_with("--") => long.push(match option.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None if takes.long.contains(&option) => (option, words.next()),
                None => (option, None),
            }),
            cluster if cluster.len() > 1 && cluster.starts_with('-') => {
                // The first option of the cluster that takes a value takes the rest of it, or the
                // next word where it ends the cluster.
                let taking = cluster[1..].find(|option| takes.short.contains(option));
                if taking == Some(cluster.len() - 2) {
                    words.next();
                }
            }
            word => operands.push(operand(word)),
        }
    }
    (operands, long)
}

#[cfg(test)]
mod tests {
    use yardlog::guards::Integration;

    use super::{Brings, Brought, Prior, brings};
    use crate::yard::session::consult::commands_of;

    fn brought(command: &str) -> Vec<(Integration, Brought)> {
        (brings(&commands_of(command), "/work/tree").into_iter())
            .map(|brings| (brings.by, brings.brought))
            .collect()
    }

    fn revisions(names: &[&str]) -> Brought {
        Brought::Revisions(names.iter().map(|&name| name.to_owned()).collect())
    }

    #[test]
    fn a_rebase_brings_the_new_base_it_names_or_else_the_upstream() {
        let rebase = |brought| vec![(Integration::Rebase, brought)];
        assert_eq!(
            brought("git rebase origin/develop"),
            rebase(revisions(&["origin/develop"]))
        );
        assert_eq!(
            brought("git rebase -i --autosquash -X theirs origin/develop feat/shelf"),
            rebase(revisions(&["origin/develop"]))
        );
        assert_eq!(
            brought("git rebase --onto develop HEAD~3"),
            rebase(revisions(&["develop"]))
        );
        assert_eq!(
            brought("git rebase --onto=develop --root"),
            rebase(revisions(&["develop"]))
        );
        assert_eq!(brought("git rebase"), rebase(Brought::Upstream));
        assert_eq!(
            brought("git rebase --exec 'cargo test' -C3"),
            rebase(Brought::Upstream)
        );
    }

    #[test]
    fn a_merge_brings_each_commit_it_names_or_else_the_upstream() {
        assert_eq!(
            brought("git merge --no-ff -m 'Merge develop' origin/develop other"),
            vec![(Integration::Merge, revisions(&["origin/develop", "other"]))]
        );
        assert_eq!(
            brought("git merge -sours develop"),
            vec![(Integration::Merge, revisions(&["develop"]))]
        );
        assert_eq!(
            brought("git merge --ff-only"),
            vec![(Integration::Merge, Brought::Upstream)]
        );
    }

    #[test]
    fn a_pull_brings_the_branches_its_refspecs_name_or_else_the_upstream() {
        assert_eq!(
            brought("git pull --rebase origin develop"),
            vec![(
                Integration::Pull,
                Brought::Pulled(vec!["develop".to_owned()])
            )]
        );
        assert_eq!(
            brought("git pull --depth 3 origin"),
            vec![(Integration::Pull, Brought::Upstream)]
        );
        assert_eq!(
            brought("git pull"),
            vec![(Integration::Pull, Brought::Upstream)]
        );
    }

    #[test]
    fn continuing_skipping_or_aborting_a_stopped_rebase_or_merge_brings_nothing() {
        for command in [
            "git rebase --continue",
            "git rebase --skip",
            "git rebase --abort",
            "git rebase --keep-base origin/develop",
            "git rebase -i --root",
            "git merge --continue",
            "git merge --abort",
            "git -c core.editor=true rebase --continue",
        ] {
            assert_eq!(brought(command), Vec::new(), "{command}");
        }
    }

    #[test]
    fn other_commands_bring_nothing_and_each_that_brings_is_found_in_its_directory() {
        for command in [
            "git status",
            "git fetch origin develop",
            "echo git rebase develop",
            "git log --oneline develop",
        ] {
            assert_eq!(brought(command), Vec::new(), "{command}");
        }
        let found = brings(
            &commands_of("git fetch && cd sub && git merge feature; git -C /else rebase develop"),
            "/work/tree",
        );
        let fetched = Prior {
            fetched: Some(Brought::Upstream),
            switched: false,
        };
        assert_eq!(
            found,
            vec![
                Brings {
                    by: Integration::Merge,
                    brought: revisions(&["feature"]),
                    dir: "/work/tree/sub".to_owned(),
                    prior: fetched.clone(),
                },
                Brings {
                    by: Integration::Rebase,
                    brought: revisions(&["develop"]),
                    dir: "/else".to_owned(),
                    prior: fetched,
                },
            ]
        );
    }

    #[test]
    fn a_dash_names_the_branch_checked_out_before_for_a_rebase_and_a_merge() {
        assert_eq!(
            brought("git merge -"),
            vec![(Integration::Merge, revisions(&["@{-1}"]))]
        );
        assert_eq!(
            brought("git rebase -i -"),
            vec![(Integration::Rebase, revisions(&["@{-1}"]))]
        );
        assert_eq!(
            brought("git merge --no-ff -- -"),
            vec![(Integration::Merge, revisions(&["@{-1}"]))]
        );
    }

    #[test]
    fn each_fetch_pull_checkout_or_switch_before_a_rebase_or_merge_is_what_moved_its_revisions() {
        let prior = |command: &str| {
            let found = brings(&commands_of(command), "/work/tree");
            found.last().map(|brings| brings.prior.clone())
        };
        let fetched = |fetched: Brought| {
            Some(Prior {
                fetched: Some(fetched),
                switched: false,
            })
        };
        let pulled = |names: &[&str]| {
            fetched(Brought::Pulled(
                names.iter().map(|&name| name.to_owned()).collect(),
            ))
        };
        assert_eq!(prior("git merge FETCH_HEAD"), Some(Prior::default()));
        assert_eq!(
            prior("git merge FETCH_HEAD; git fetch"),
            Some(Prior::default())
        );
        assert_eq!(
            prior("git fetch origin develop && git merge FETCH_HEAD"),
            pulled(&["develop"])
        );
        assert_eq!(
            prior("git fetch origin develop; git pull origin main && git merge FETCH_HEAD"),
            pulled(&["develop", "main"])
        );
        for command in [
            "git fetch origin && git rebase origin/develop",
            "git fetch --multiple origin upstream && git merge FETCH_HEAD",
            "git fetch --all && git rebase origin/develop",
            "git remote update && git rebase origin/develop",
            "git fetch origin develop && git fetch && git merge FETCH_HEAD",
        ] {
            assert_eq!(prior(command), fetched(Brought::Upstream), "{command}");
        }
        for command in [
            "git checkout develop && git pull && git checkout - && git merge -",
            "git switch develop; git switch feat/shelf; git merge -",
        ] {
            let moved = prior(command).unwrap();
            assert!(moved.switched, "{command}");
        }
    }
}
