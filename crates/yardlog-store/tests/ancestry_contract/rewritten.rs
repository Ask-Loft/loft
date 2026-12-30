//! A branch whose commits were rewritten: it was amended or moved since `main` merged it, so that
//! only its reflog tells which commit was merged, or the forge rebased its own copy before it
//! merged that, so that `main` holds the same changes in other commits. Real git and the simulator
//! must answer alike which commits a branch's tip once was and how many of its commits make a
//! change `main` lacks, and tell the store alike with which commit each branch was merged.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{Built, branch, chain_call, graph, merged, reaching, root, tips};
use crate::common::{
    ABSENT, OURS, Scratch, answer_alike, commits, initialized, printed, root_file, simulated,
    unborn,
};
use software_plant::GitScenario;
use software_plant::real_git::real_git;
use yardlog_store::ancestry::{Arrival, PAST_TIPS, UNMATCHED};
use yardlog_store::git::YardGit;

/// The name of each Yard Log's own branch, below `feat/`, that `main` holds the Yard Log of though
/// git shows no merge of the branch.
const UNMERGED: [&str; 4] = [
    // It was merged, moved onto `main` with that merge and went on, but this repository has it as
    // another clone gives it: its reflog holds its tip alone.
    "elsewhere",
    // A branch cut from it was merged first, and it was then amended.
    "reworked",
    // A branch cut from it was merged first, and `main` then picked the one commit it went on with.
    "picked",
    // The forge rebased its copy and merged that, and it went on with the commits as they were.
    "diverged",
];

/// The name of each Yard Log's own branch, below `feat/`, that was merged into `main`.
const OWN: [&str; 6] = [
    // It was merged, moved onto `main` with that merge, and went on: its first-parent chain is
    // `main`'s from there on.
    "forwarded",
    // It was merged after a branch cut from it, and was then amended.
    "amended",
    // The forge rebased its copy and merged that, and it still holds the commits as they were.
    "rewritten",
    // So was this one, and a commit of `main` then changed its Yard Log.
    "noted",
    // A branch cut from it held all of it when the forge rebased and merged that one.
    "carried",
    // The forge rebased its copy onto `main` and moved `main` there, with no merge commit: the first
    // of the commits it made brought Yard Log in.
    "replanted",
];

/// A branch of which the repository keeps no reflog.
const UNLOGGED: &str = "unlogged";

impl Built<'_> {
    /// Makes the last commit of the Yard Log `name`'s branch again, with other work.
    pub(super) fn amended(&self, name: &str) {
        self.git(&["switch", "--quiet", &branch(name)]);
        self.dir.put(&format!("repo/{name}.txt"), "other work");
        self.git(&["add", "-A"]);
        self.onto(
            &branch(name),
            &["commit", "--quiet", "--amend", "-m", "again"],
        );
    }

    /// Makes the branch of the Yard Log `name` again at its tip, with a reflog that starts there.
    pub(super) fn made_anew(&self, name: &str) {
        let name = branch(name);
        self.git(&["switch", "--quiet", "--detach", &name]);
        self.git(&["branch", "--quiet", "-D", &name]);
        self.git(&["branch", "--quiet", &name]);
    }

    /// Merges the branch `name` into `main` as a forge does that rebases it onto `main`, which went
    /// on, first: the branch here keeps its commits as they were.
    fn rebased_and_merged(&self, name: &str) -> Arrival {
        self.rebased(name, "--no-ff")
    }

    /// Rebases a copy of the branch `name` onto `main`, which went on, as a forge does, merges it
    /// into `main` in the way `how` says and gives the commit then at the tip of `main`.
    fn rebased(&self, name: &str, how: &str) -> Arrival {
        self.git(&["switch", "--quiet", "main"]);
        self.commit(&format!("{name}-main.txt"), "main");
        self.git(&["switch", "--quiet", "-c", "forge", &branch(name)]);
        self.onto("forge", &["rebase", "--quiet", "main"]);
        let tip = self.onto("main", &["merge", "--quiet", how, "forge"]);
        self.git(&["branch", "--quiet", "-D", "forge"]);
        tip
    }
}

/// A repository on `main` that holds each Yard Log of [`UNMERGED`] and [`OWN`], beside the branch
/// [`UNLOGGED`], and the commit that merged the branch of each of the latter.
fn repository(dir: &Scratch) -> (PathBuf, BTreeMap<&'static str, Arrival>) {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    let mut own = BTreeMap::new();
    for name in ["forwarded", "elsewhere"] {
        built.opened(name);
        own.insert(name, built.merged(name));
        built.onto(&branch(name), &["merge", "--quiet", "--ff-only", "main"]);
        built.went_on(name, "more");
    }
    built.made_anew("elsewhere");
    own.remove("elsewhere");
    built.stacked("amended");
    own.insert("amended", built.merged("amended"));
    built.amended("amended");
    built.stacked("reworked");
    built.amended("reworked");
    built.stacked("picked");
    built.onto("main", &["cherry-pick", &branch("picked")]);
    for name in ["rewritten", "noted", "diverged"] {
        built.opened(name);
        built.went_on(name, "more");
        own.insert(name, built.rebased_and_merged(name));
    }
    built.noted("noted");
    built.went_on("diverged", "yet more");
    own.remove("diverged");
    built.opened("carried");
    built.git(&["switch", "--quiet", "-c", &branch("next")]);
    built.commit("next.txt", "next");
    own.insert("carried", built.rebased_and_merged("next"));
    built.opened("replanted");
    built.wrote("replanted");
    let last = built.rebased("replanted", "--ff-only");
    let mut all = commits(&built.repo).into_iter();
    let first = all.find(|each| last.parents == [each.commit.as_str()]);
    own.insert("replanted", first.unwrap());
    let unlogged = ["-c", "core.logAllRefUpdates=false", "branch", UNLOGGED];
    built.git(&unlogged);
    (built.repo, own)
}

/// `scenario`, given the reflog of each branch of the repository `repo` real git made, the commits
/// that were at its tip and what moved it to each, and the change each commit of `repo` makes.
pub(super) fn rewrites(mut scenario: GitScenario, repo: &Path) -> GitScenario {
    for (branch, _) in tips(repo) {
        let told = |format| printed(repo, &["reflog", "show", format, &branch, "--"]);
        let (past, subjects) = (told("--format=%H"), told("--format=%gs"));
        let [past, subjects] = [&past, &subjects].map(|told| told.lines().collect::<Vec<_>>());
        let logged = scenario.once_at(&branch, &past);
        scenario = logged.with_reflog(&branch, &subjects);
    }
    for Arrival { commit, .. } in commits(repo) {
        scenario = scenario.patching(&commit, &printed(repo, &["show", "--format=", &commit]));
    }
    scenario
}

fn past_tips_call(branch: &str) -> Vec<String> {
    let reference = format!("refs/heads/{branch}");
    let call = PAST_TIPS.into_iter().chain([reference.as_str(), "--"]);
    call.map(str::to_owned).collect()
}

fn unmatched_call(other: &str, revision: &str) -> Vec<String> {
    let range = format!("{other}...{revision}");
    let call = UNMATCHED.into_iter().chain([range.as_str(), "--"]);
    call.map(str::to_owned).collect()
}

/// The calls asked of each branch of `repo`, of the commit that brought its Yard Log to `main` where
/// one did, and of what names no commit there, by a name or by a commit id.
fn calls(repo: &Path) -> Vec<Vec<String>> {
    let mut calls = vec![
        past_tips_call("missing"),
        unmatched_call("main", "missing"),
        unmatched_call("missing", "main"),
        unmatched_call(ABSENT[0], ABSENT[1]),
    ];
    for absent in ABSENT {
        calls.push(past_tips_call(absent));
        calls.push(unmatched_call("main", absent));
        calls.push(unmatched_call(absent, "missing"));
    }
    let real = YardGit::from_command(real_git);
    for (branch, _) in tips(repo) {
        let own = format!("refs/heads/{branch}");
        calls.push(past_tips_call(&branch));
        calls.push(unmatched_call("main", &own));
        calls.push(unmatched_call(&own, "main"));
        let root = root_file(&format!(".yard/{branch}/yardlog.yaml"), OURS);
        if let Some(brought) = real.reached(repo, "main", &root).unwrap() {
            calls.push(chain_call(&brought.commit, &own));
            calls.push(unmatched_call(&brought.commit, &own));
        }
    }
    calls
}

#[test]
fn the_simulator_answers_which_commits_a_branch_was_at_and_which_of_its_changes_another_lacks() {
    let (one, other) = (Scratch::new(), Scratch::new());
    for (case, repo) in [
        ("rewritten", repository(&one).0),
        ("merged", merged(&other).0),
    ] {
        answer_alike(case, &repo, &rewrites(graph(&repo), &repo), &calls(&repo));
    }
}

#[test]
fn where_there_is_no_commit_or_no_repository_the_simulator_tells_of_no_rewritten_one() {
    let calls = [past_tips_call("main"), unmatched_call("main", "main")];
    let (empty, outside) = (Scratch::new(), Scratch::new());
    let unborn_main = GitScenario::clean_on("main").orphan();
    answer_alike("no commit yet", &unborn(&empty), &unborn_main, &calls);
    let nowhere = GitScenario::outside_repository();
    answer_alike("outside a repository", &outside.0, &nowhere, &calls);
}

#[test]
fn a_branch_rewritten_since_was_merged_with_the_commit_its_reflog_or_the_same_changes_tell() {
    let dir = Scratch::new();
    let (repo, own) = repository(&dir);
    let scenario = reaching(rewrites(graph(&repo), &repo), &repo, &UNMERGED);
    let scenario = reaching(scenario, &repo, &OWN);
    let plant = Scratch::new();
    let real = YardGit::from_command(real_git);
    for git in [&real, &simulated(&scenario, &plant.0)] {
        for name in UNMERGED.into_iter().chain(OWN) {
            let root = root_file(&root(name), OURS);
            assert!(real.holds(&repo, "main", &root).unwrap(), "{name}");
            let merge = git.own_merge(&repo, "main", &branch(name), &root);
            assert_eq!(merge.unwrap().as_ref(), own.get(name), "{name}");
        }
    }
}
