//! A branch that is not what its name or its first-parent chain alone tell: one that only stands on
//! commits of the base branch, as after a rebase onto it, some of which a release then merges; and a
//! later branch of the name of one that was merged and deleted. Real git and the simulator must tell
//! the store alike with which commit each Yard Log's own branch was merged, and which was not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::rewritten::rewrites;
use super::{Built, branch, graph, id, reaching, root, showing};
use crate::common::{OTHER, OURS, Scratch, initialized, printed, root_file, root_text, simulated};
use software_plant::GitScenario;
use software_plant::real_git::real_git;
use yardlog_store::ancestry::{Arrival, Heads};
use yardlog_store::git::YardGit;

/// The name of each Yard Log's own branch, below `feat/`, that `main` holds the Yard Log of though
/// git shows no merge of the branch. A branch cut from each was merged first.
const UNMERGED: [&str; 4] = [
    // It was rebased onto `main`, whose commits a release then merged, and it went on.
    "based",
    // It was reset to the tip of `main`, which a release then merged, and it went on.
    "reset",
    // It was rebased onto a commit `main` made after a release, which the next release then merged.
    "again",
    // It was rebased onto `main`, merged with no more of its Yard Log, and went on.
    "unwritten",
];

/// The name of each Yard Log's own branch, below `feat/`, that was merged into `main`.
const OWN: [&str; 6] = [
    // A branch cut from it was merged first. It was rebased onto `main`, wrote more of its Yard Log,
    // was merged itself, and went on.
    "landed",
    // So was this one, with no more of its Yard Log, and it did not go on.
    "settled",
    // It was merged and deleted, and a later branch of its name, cut from `main`, went on.
    "reused",
    // The later branch of its name was cut from a commit that never held its Yard Log.
    "older",
    // The later branch of its name opened a Yard Log of its own, and came from another clone.
    "renewed",
    // It was squashed and deleted, and a later branch of its name, cut from `main`, went on.
    "squashed",
];

/// A repository on `main`, and the commit that merged the own branch of each Yard Log merged there,
/// by the name of that Yard Log.
pub(super) type Merged = (PathBuf, BTreeMap<&'static str, Arrival>);

impl Built<'_> {
    /// Moves the branch of the Yard Log `name` onto `main` as a rebase does.
    pub(super) fn based(&self, name: &str) {
        self.onto(&branch(name), &["rebase", "--quiet", "main"]);
    }

    /// Merges `main` into the branch `release`, moves `main` to that merge commit and gives it.
    pub(super) fn released(&self) -> Arrival {
        self.onto("release", &["merge", "--quiet", "--no-ff", "main"]);
        self.onto("main", &["merge", "--quiet", "--ff-only", "release"])
    }

    /// Commits on `main` a file of its own, named `name`.
    pub(super) fn main_went_on(&self, name: &str) {
        self.git(&["switch", "--quiet", "main"]);
        self.commit(&format!("{name}.txt"), "main");
    }

    /// Deletes the branch of the Yard Log `name` and makes a later one of its name from `from`.
    pub(super) fn made_later(&self, name: &str, from: &str) {
        let name = branch(name);
        self.git(&["switch", "--quiet", "main"]);
        self.git(&["branch", "--quiet", "-D", &name]);
        self.git(&["branch", "--quiet", "--no-track", &name, from]);
    }
}

/// A repository on `main` that holds each Yard Log of [`UNMERGED`] and [`OWN`], and the commit that
/// merged the branch of each of the latter.
fn repository(dir: &Scratch) -> Merged {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    built.git(&["branch", "--quiet", "release"]);
    for name in ["based", "reset", "again", "unwritten", "landed", "settled"] {
        built.stacked(name);
    }
    built.main_went_on("first");
    built.based("based");
    built.git(&["switch", "--quiet", &branch("reset")]);
    built.git(&["reset", "--quiet", "--hard", "main"]);
    built.went_on("reset", "yet more");
    built.released();
    built.main_went_on("second");
    for name in ["again", "unwritten", "landed", "settled"] {
        built.based(name);
    }
    built.released();
    let mut own = BTreeMap::new();
    built.wrote("landed");
    for name in ["landed", "settled", "unwritten"] {
        own.insert(name, built.merged(name));
    }
    own.remove("unwritten");
    built.went_on("landed", "yet more");
    built.went_on("unwritten", "yet more");
    for name in ["reused", "older", "renewed"] {
        built.opened(name);
        own.insert(name, built.merged(name));
    }
    built.opened("squashed");
    own.insert("squashed", built.squashed("squashed"));
    built.main_went_on("third");
    built.made_later("older", "release");
    for name in ["reused", "renewed", "squashed"] {
        built.made_later(name, "main");
    }
    for name in ["reused", "older", "squashed"] {
        built.went_on(name, "later");
    }
    built.git(&["switch", "--quiet", &branch("renewed")]);
    built.commit(&root("renewed"), &root_text(OTHER));
    built.made_anew("renewed");
    built.git(&["switch", "--quiet", "main"]);
    (built.repo, own)
}

/// The simulator, given the commits of the repository `repo` real git made, the reflog of each of
/// its branches, and how each of the Yard Logs `names` reached `main`, its own branch and the commit
/// that branch was made at.
pub(super) fn scripted(repo: &Path, names: &[&str]) -> GitScenario {
    let mut scenario = reaching(rewrites(graph(repo), repo), repo, names);
    for name in names {
        let log = printed(
            repo,
            &["reflog", "show", "--format=%H", &branch(name), "--"],
        );
        let made_at = log.lines().last().unwrap();
        scenario = showing(scenario, repo, name, made_at);
    }
    scenario
}

/// Asserts that real git and the simulator each tell the store with which commit `main`, which holds
/// the Yard Log of each of `names`, merged its own branch: in the repository that `made` builds, the
/// one it gives, and none where it gives none.
pub(super) fn told_alike(made: fn(&Scratch) -> Merged, names: &[&str]) {
    let (dir, plant) = (Scratch::new(), Scratch::new());
    let (repo, own) = made(&dir);
    let real = YardGit::from_command(real_git);
    for git in [&real, &simulated(&scripted(&repo, names), &plant.0)] {
        for name in names {
            let root = root_file(&root(name), OURS);
            assert!(real.holds(&repo, "main", &root).unwrap(), "{name}");
            let merge = git.own_merge(&repo, "main", &branch(name), &root);
            assert_eq!(merge.unwrap().as_ref(), own.get(name), "{name}");
        }
    }
}

#[test]
fn a_release_that_merged_commits_a_branch_only_stands_on_did_not_merge_that_branch() {
    told_alike(repository, &UNMERGED);
}

#[test]
fn a_branch_rebased_onto_its_base_or_deleted_for_a_later_one_of_its_name_was_merged_all_the_same() {
    told_alike(repository, &OWN);
}

#[test]
fn a_later_branch_of_the_name_of_a_merged_one_is_no_head_the_base_took_over() {
    let (dir, plant) = (Scratch::new(), Scratch::new());
    let (repo, own) = repository(&dir);
    let scenario = scripted(&repo, &["squashed"]);
    for git in [
        YardGit::from_command(real_git),
        simulated(&scenario, &plant.0),
    ] {
        let heads = Heads {
            branch: "refs/heads/feat/squashed",
            recorded: None,
        };
        let root = root_file(&root("squashed"), OURS);
        let told = git.took_over(&repo, "main", &heads, &root, &own["squashed"]);
        assert_eq!(told.unwrap(), None);
    }
}

#[test]
fn a_branch_made_again_from_the_remote_s_copy_of_it_is_the_head_its_base_took_over() {
    let (dir, plant) = (Scratch::new(), Scratch::new());
    let repo = initialized(&dir, "repo");
    let built = Built { dir: &dir, repo };
    built.commit("start.txt", "start");
    for name in ["short", "full"] {
        built.opened(name);
        built.went_on(name, "more");
        let (own, copy) = (branch(name), format!("refs/remotes/origin/feat/{name}"));
        built.onto("main", &["merge", "--quiet", "--ff-only", &own]);
        built.git(&["update-ref", &copy, &own]);
        built.main_went_on(name);
    }
    built.made_later("short", "origin/feat/short");
    built.made_later("full", "refs/remotes/origin/feat/full");
    let repo = &built.repo;
    let scenario = scripted(repo, &["short", "full"]);
    for git in [
        YardGit::from_command(real_git),
        simulated(&scenario, &plant.0),
    ] {
        for name in ["short", "full"] {
            let (own, root) = (branch(name), root_file(&root(name), OURS));
            let merge = git.own_merge(repo, "main", &own, &root).unwrap().unwrap();
            let heads = Heads {
                branch: &format!("refs/heads/{own}"),
                recorded: None,
            };
            let told = git.took_over(repo, "main", &heads, &root, &merge);
            assert_eq!(told.unwrap(), Some(id(repo, &own)), "{name}");
        }
    }
}
