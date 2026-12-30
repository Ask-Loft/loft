//! The git contract of the calls with which Yard Client learns which commit of a base branch merged
//! a Yard Log's own branch: the commits of a revision's first-parent chain that another does not
//! reach, those of them that changed the Yard Log, and the newest commit two revisions both hold. A
//! branch cut from another carries its Yard Log, and may be merged first; and a base branch may
//! take over a branch's own commits unchanged ([`took_over`]). Real git in a scratch repository and
//! the Software Plant's git simulator must answer them alike, byte for byte, and tell the store
//! alike with which commit each branch was merged, and which was not.

mod took_over;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::{
    ABSENT, OURS, Scratch, commits, dated, descending, initialized, reply, root_file, root_text,
    simulated, unborn,
};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::ancestry::{Arrival, CHAIN, CHANGED, COMMON_COMMIT};
use yardlog_store::git::YardGit;

/// When every commit on a branch is made, in seconds.
const AT: u64 = 1000;
/// When every commit that merges a branch is made, in seconds.
const MERGED: u64 = 2000;

/// The name of each Yard Log's own branch, below `feat/`, that `main` holds the Yard Log of though
/// git shows no merge of the branch.
const UNMERGED: [&str; 6] = [
    // The branch cut from it was merged first, and it went on.
    "first",
    // Two branches cut from it were merged, the second with more of its Yard Log, and it went on.
    "twice",
    // The branch cut from it had taken in what came after the cut.
    "synced",
    // It then took `main` in, and the branch cut from it with that.
    "pulled",
    // It was then rebased onto `main`.
    "rebased",
    // It was merged itself, moved onto `main` with that merge, and went on: its first-parent chain
    // is `main`'s from there on, as where another branch was merged and it was rebased.
    "forwarded",
];

/// The name of each Yard Log's own branch, below `feat/`, that was merged into `main`.
const OWN: [&str; 13] = [
    // It was merged itself, and went on.
    "own",
    // It was merged itself, went on, was merged again and went on.
    "again",
    // It was merged itself, went on, and a branch cut from it then was merged too.
    "followed",
    // It was the third parent of its merge commit, and went on.
    "octopus",
    // It was squashed into `main`, and went on.
    "squashed",
    // The branch cut from it was merged first, and brought all it holds.
    "whole",
    // It was merged after the branch cut from it.
    "later",
    // It was merged after the branch cut from it, went on, was merged again and went on.
    "both",
    // It was merged after the branch cut from it, and before another.
    "between",
    // It was squashed into `main` after the branch cut from it was merged, and went on.
    "flattened",
    // Its commits were made again on `main` after the branch cut from it was merged, as a rebase
    // makes them, the second of them with more of its Yard Log, and it went on.
    "replayed",
    // The branch cut from it was merged first, and it is deleted: nothing tells whose commits came.
    "gone",
    // It was merged after the branch cut from it, with more of its Yard Log, and is deleted.
    "vanished",
];

fn branch(name: &str) -> String {
    format!("feat/{name}")
}

fn root(name: &str) -> String {
    format!(".yard/feat/{name}/yardlog.yaml")
}

/// The id of the commit `revision` names in `repo`.
fn id(repo: &Path, revision: &str) -> String {
    let printed = git_output(repo, &["rev-parse", revision]).stdout;
    String::from_utf8(printed).unwrap().trim_end().to_owned()
}

/// The repository being built, on whichever branch the last step left checked out.
struct Built<'a> {
    dir: &'a Scratch,
    repo: PathBuf,
}

impl Built<'_> {
    fn git(&self, args: &[&str]) {
        git(&self.repo, args);
    }

    /// Commits `text` at `path` on the branch checked out.
    fn commit(&self, path: &str, text: &str) {
        self.dir.put(&format!("repo/{path}"), text);
        self.git(&["add", "-A"]);
        dated(&self.repo, AT, &["commit", "--quiet", "-m", path]);
    }

    /// Runs `call` on the branch `into` at [`MERGED`], and gives the commit it leaves at the tip.
    fn onto(&self, into: &str, call: &[&str]) -> Arrival {
        self.git(&["switch", "--quiet", into]);
        dated(&self.repo, MERGED, call);
        let tip = id(&self.repo, "HEAD");
        let mut all = commits(&self.repo).into_iter();
        all.find(|each| each.commit == tip).unwrap()
    }

    /// Merges the branch of the Yard Log `name` into `main` by a merge commit.
    fn merged(&self, name: &str) -> Arrival {
        self.onto("main", &["merge", "--quiet", "--no-ff", &branch(name)])
    }

    /// Squashes the branch of the Yard Log `name` into one commit of `main`.
    fn squashed(&self, name: &str) -> Arrival {
        self.onto("main", &["merge", "--quiet", "--squash", &branch(name)]);
        self.onto("main", &["commit", "--quiet", "-m", "squash"])
    }

    /// Opens the Yard Log `name` on a new branch of its own, cut from `main`.
    fn opened(&self, name: &str) {
        self.git(&["switch", "--quiet", "-c", &branch(name), "main"]);
        self.commit(&root(name), &root_text(OURS));
    }

    /// Commits `more` on the branch of the Yard Log `name`.
    fn went_on(&self, name: &str, more: &str) {
        self.git(&["switch", "--quiet", &branch(name)]);
        self.commit(&format!("{name}.txt"), more);
    }

    /// Commits more of the Yard Log `name` on its branch.
    fn wrote(&self, name: &str) {
        self.git(&["switch", "--quiet", &branch(name)]);
        self.commit(&root(name), &format!("{}more: true\n", root_text(OURS)));
    }

    /// Cuts the branch `next` from the branch of the Yard Log `name`, and merges it into `main`.
    fn cut_and_merged(&self, name: &str, next: &str) -> Arrival {
        self.git(&["switch", "--quiet", "-c", &branch(next), &branch(name)]);
        self.commit(&format!("{next}.txt"), "next");
        self.merged(next)
    }

    /// Opens the Yard Log `name`, merges a branch cut from its own into `main`, and goes on.
    fn stacked(&self, name: &str) -> Arrival {
        self.opened(name);
        let first = self.cut_and_merged(name, &format!("{name}-next"));
        self.went_on(name, "more");
        first
    }
}

/// Makes the Yard Logs of [`UNMERGED`].
fn unmerged(built: &Built) {
    for name in ["first", "twice", "pulled", "rebased"] {
        built.stacked(name);
    }
    built.wrote("twice");
    built.cut_and_merged("twice", "twice-more");
    built.went_on("twice", "yet more");
    built.onto(&branch("pulled"), &["merge", "--quiet", "--no-ff", "main"]);
    built.onto(&branch("rebased"), &["rebase", "--quiet", "main"]);
    built.opened("synced");
    built.git(&["branch", "--quiet", &branch("synced-next")]);
    built.went_on("synced", "more");
    let (synced, next) = (branch("synced"), branch("synced-next"));
    built.onto(&next, &["merge", "--quiet", "--no-ff", &synced]);
    built.merged("synced-next");
    built.went_on("synced", "and more");
    built.opened("forwarded");
    built.merged("forwarded");
    let forwarded = branch("forwarded");
    built.onto(&forwarded, &["merge", "--quiet", "--ff-only", "main"]);
    built.went_on("forwarded", "more");
}

/// Makes the Yard Logs of [`OWN`] whose own branch was merged before any cut from it, and gives
/// the commit that merged each.
fn merged_first(built: &Built) -> BTreeMap<&'static str, Arrival> {
    let mut own = BTreeMap::new();
    for name in ["own", "again", "followed"] {
        built.opened(name);
        own.insert(name, built.merged(name));
        built.went_on(name, "more");
    }
    built.merged("again");
    built.went_on("again", "yet more");
    built.cut_and_merged("followed", "followed-next");
    built.went_on("followed", "yet more");
    built.opened("octopus");
    built.git(&["switch", "--quiet", "-c", "beside", "main"]);
    built.commit("beside.txt", "beside");
    let both = ["merge", "--quiet", "--no-ff", "beside", &branch("octopus")];
    own.insert("octopus", built.onto("main", &both));
    built.went_on("octopus", "more");
    built.opened("squashed");
    own.insert("squashed", built.squashed("squashed"));
    built.went_on("squashed", "more");
    own
}

/// Makes the Yard Logs of [`OWN`] that a branch cut from their own brought to `main` first, and
/// gives the commit that merged each.
fn merged_later(built: &Built) -> BTreeMap<&'static str, Arrival> {
    let mut own = BTreeMap::new();
    built.opened("whole");
    own.insert("whole", built.cut_and_merged("whole", "whole-next"));
    for name in ["later", "both", "between"] {
        built.stacked(name);
        own.insert(name, built.merged(name));
    }
    built.went_on("both", "yet more");
    built.merged("both");
    built.went_on("both", "still more");
    built.went_on("between", "yet more");
    built.cut_and_merged("between", "between-more");
    built.went_on("between", "and more");
    for name in ["flattened", "replayed", "vanished"] {
        built.stacked(name);
        built.wrote(name);
    }
    own.insert("flattened", built.squashed("flattened"));
    built.went_on("flattened", "yet more");
    let last = branch("replayed");
    let again = built.onto("main", &["cherry-pick", &format!("{last}~1"), &last]);
    own.insert("replayed", again);
    built.went_on("replayed", "yet more");
    own.insert("vanished", built.merged("vanished"));
    own.insert("gone", built.stacked("gone"));
    built.git(&["switch", "--quiet", "main"]);
    for name in ["gone", "vanished"] {
        built.git(&["branch", "--quiet", "-D", &branch(name)]);
    }
    own
}

/// A branch that shares no commit with `main`.
const LONE: &str = "lone";

/// A repository on `main` that holds each Yard Log of [`UNMERGED`] and [`OWN`], beside the branch
/// [`LONE`], and the commit that merged the branch of each of the latter.
fn merged(dir: &Scratch) -> (PathBuf, BTreeMap<&'static str, Arrival>) {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    unmerged(&built);
    let mut own = merged_first(&built);
    own.append(&mut merged_later(&built));
    built.git(&["switch", "--quiet", "--orphan", LONE]);
    built.commit("lone.txt", "lone");
    built.commit("lone.txt", "more");
    built.git(&["switch", "--quiet", "main"]);
    (built.repo, own)
}

/// Each branch of `repo`, and the commit at its tip.
fn tips(repo: &Path) -> Vec<(String, String)> {
    let format = "--format=%(refname:short) %(objectname)";
    let output = git_output(repo, &["for-each-ref", format, "refs/heads"]);
    let printed = String::from_utf8(output.stdout).unwrap();
    (printed.lines())
        .filter_map(|line| line.split_once(' '))
        .map(|(branch, tip)| (branch.to_owned(), tip.to_owned()))
        .collect()
}

/// The paths that `commit` changed in `repo` from what its first parent held.
fn changes(repo: &Path, commit: &Arrival) -> Vec<String> {
    let id = commit.commit.as_str();
    let changed = match commit.parents.first() {
        Some(first) => git_output(repo, &["diff", "--name-only", first, id]),
        None => git_output(repo, &["ls-tree", "-r", "--name-only", id]),
    };
    let printed = String::from_utf8(changed.stdout).unwrap();
    printed.lines().map(str::to_owned).collect()
}

/// The simulator on `main`, given the commits and the tips of the repository `repo` real git made.
fn graph(repo: &Path) -> GitScenario {
    let scenario = GitScenario::clean_on("main").committed("tip", &[]);
    let mut scenario = descending(scenario, repo);
    for commit in commits(repo) {
        let paths = changes(repo, &commit);
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        scenario = scenario.changing(&commit.commit, commit.at.unix_seconds(), &paths);
    }
    for (branch, tip) in tips(repo) {
        scenario = scenario.with_branch(&branch).at_tip(&branch, &tip);
    }
    scenario
}

/// `scenario` with the commit that brought the Yard Log `name` to `branch`, where one did in the
/// repository `repo` real git made.
fn bringing(scenario: GitScenario, repo: &Path, branch: &str, name: &str) -> GitScenario {
    let real = YardGit::from_command(real_git);
    let brought = real.reached(repo, branch, &root_file(&root(name), OURS));
    match brought.unwrap() {
        Some(arrival) => {
            let commit = (arrival.commit.as_str(), arrival.at.unix_seconds());
            scenario.bringing(branch, &root(name), OURS, commit)
        }
        None => scenario,
    }
}

/// The simulator's `merged`, given the commit that brought each Yard Log to `main`.
fn scripted(repo: &Path) -> GitScenario {
    let logs = UNMERGED.into_iter().chain(OWN);
    logs.fold(graph(repo), |scenario, name| {
        bringing(scenario, repo, "main", name)
    })
}

/// Asserts that real git in `dir` and the simulator, as `scenario` scripts it, answer each of
/// `calls` alike.
fn answer_alike(dir: &Path, scenario: &GitScenario, calls: &[Vec<String>]) {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    for call in calls {
        let real = real_git().arg("-C").arg(dir).args(call).output().unwrap();
        let simulated = simulator
            .apply(&mut Command::new("git"))
            .arg("-C")
            .arg(dir)
            .args(call)
            .output()
            .unwrap();
        assert_eq!(reply(&simulated), reply(&real), "git {call:?}");
    }
}

fn chain_call(other: &str, revision: &str) -> Vec<String> {
    let range = format!("{other}..{revision}");
    let call = CHAIN.into_iter().chain([range.as_str(), "--"]);
    call.map(str::to_owned).collect()
}

fn changed_call(other: &str, revision: &str, name: &str) -> Vec<String> {
    let (range, path) = (format!("{other}..{revision}"), format!(":/{}", root(name)));
    let call = CHANGED
        .into_iter()
        .chain([range.as_str(), "--", path.as_str()]);
    call.map(str::to_owned).collect()
}

fn common_commit_call(one: &str, other: &str) -> Vec<String> {
    let call = COMMON_COMMIT.into_iter().chain([one, other]);
    call.map(str::to_owned).collect()
}

/// The revisions of which it is asked which commit they and `main` both hold: each branch of a Yard
/// Log, by its name and named in full, the branch checked out, one that shares no commit with it,
/// and those that name no commit, by a name or by a commit id.
fn compared() -> Vec<String> {
    let own = UNMERGED.into_iter().chain(OWN).map(branch);
    let own = own.flat_map(|branch| [format!("refs/heads/{branch}"), branch]);
    let others = ["main", LONE, "missing", "refs/heads/missing"];
    own.chain(others.into_iter().chain(ABSENT).map(str::to_owned))
        .collect()
}

#[test]
fn the_simulator_answers_which_commit_two_revisions_both_hold_as_real_git_does() {
    let repository = Scratch::new();
    let (dir, _) = merged(&repository);
    let mut calls = vec![
        common_commit_call("main", "HEAD"),
        common_commit_call(LONE, "HEAD"),
        common_commit_call("missing", "gone"),
    ];
    for absent in ABSENT {
        calls.push(common_commit_call("missing", absent));
        calls.push(common_commit_call(absent, "missing"));
    }
    for revision in compared() {
        calls.push(common_commit_call("main", &revision));
        calls.push(common_commit_call(&revision, "main"));
    }
    for Arrival { commit, .. } in commits(&dir) {
        calls.push(common_commit_call(&commit, "main"));
        calls.push(common_commit_call(&commit, &branch("both")));
    }
    answer_alike(&dir, &scripted(&dir), &calls);
}

#[test]
fn the_store_learns_the_same_common_commits_from_the_simulator_and_real_git() {
    let repository = Scratch::new();
    let (dir, _) = merged(&repository);
    let plant = Scratch::new();
    let id = |revision: &str| Some(id(&dir, revision));
    let own = format!("refs/heads/{}", branch("own"));
    for git in [
        YardGit::from_command(real_git),
        simulated(&scripted(&dir), &plant.0),
    ] {
        let shared = |one: &str, other: &str| git.merge_base(&dir, one, other).unwrap();
        // The commit that `main` merged, neither the merge commit nor what came after it.
        assert_eq!(shared("main", &own), id("feat/own~1"));
        assert_eq!(shared(&own, "main"), id("feat/own~1"));
        assert_eq!(shared("main", "HEAD"), id("main"));
        let named = [LONE, "missing", "refs/heads/feat/gone", "", "--all"];
        for none in named.into_iter().chain(ABSENT) {
            assert_eq!(shared("main", none), None, "{none}");
            assert_eq!(shared(none, "main"), None, "{none}");
        }
    }
}

#[test]
fn the_simulator_answers_how_commits_descend_from_each_other_as_real_git_does() {
    let repository = Scratch::new();
    let (dir, _) = merged(&repository);
    let mut calls = vec![chain_call(ABSENT[0], ABSENT[1])];
    for unknown in ["missing"].into_iter().chain(ABSENT) {
        calls.push(chain_call(unknown, "main"));
        calls.push(chain_call("main", unknown));
        calls.push(changed_call(unknown, "main", "own"));
        calls.push(changed_call("main", unknown, "own"));
        calls.push(chain_call("missing", unknown));
        calls.push(chain_call(unknown, "missing"));
    }
    for commit in commits(&dir) {
        calls.push(chain_call(&commit.commit, "main"));
    }
    for name in UNMERGED.into_iter().chain(OWN) {
        let own = format!("refs/heads/{}", branch(name));
        calls.push(chain_call("main", &own));
        calls.push(changed_call(LONE, "main", name));
        calls.push(changed_call(LONE, &own, name));
    }
    answer_alike(&dir, &scripted(&dir), &calls);
}

#[test]
fn before_the_first_commit_the_simulator_and_real_git_find_no_commit_to_start_from() {
    let repository = Scratch::new();
    let scenario = GitScenario::clean_on("main").orphan();
    let calls = [
        chain_call("main", "main"),
        changed_call("main", "main", "own"),
        common_commit_call("main", "main"),
        common_commit_call("refs/heads/main", "HEAD"),
    ];
    answer_alike(&unborn(&repository), &scenario, &calls);
}

#[test]
fn outside_a_repository_the_simulator_and_real_git_tell_nothing_of_how_commits_descend() {
    let calls = [
        chain_call("main", "main"),
        changed_call("main", "main", "own"),
        common_commit_call("main", "main"),
    ];
    answer_alike(
        &Scratch::new().0,
        &GitScenario::outside_repository(),
        &calls,
    );
}

/// Asserts that real git and the simulator each tell the store that `main`, which holds the Yard
/// Log of each of `names`, merged its own branch with the commit that `told` gives from those of
/// [`OWN`], and none where it gives none.
fn told_alike(names: &[&str], told: impl Fn(&BTreeMap<&str, Arrival>, &str) -> Option<Arrival>) {
    let repository = Scratch::new();
    let (dir, own) = merged(&repository);
    let plant = Scratch::new();
    let real = YardGit::from_command(real_git);
    for git in [&real, &simulated(&scripted(&dir), &plant.0)] {
        for name in names {
            let root = root_file(&root(name), OURS);
            assert!(real.holds(&dir, "main", &root).unwrap(), "{name}");
            let merge = git.own_merge(&dir, "main", &branch(name), &root);
            assert_eq!(merge.unwrap(), told(&own, name), "{name}");
        }
    }
}

#[test]
fn a_branch_was_merged_with_the_first_commit_that_merged_one_of_its_own_or_changed_its_yard_log() {
    told_alike(&OWN, |own, name| Some(own[name].clone()));
}

#[test]
fn a_branch_was_not_merged_where_another_brought_its_yard_log_and_its_own_holds_more() {
    told_alike(&UNMERGED, |_, _| None);
}
