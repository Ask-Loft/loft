//! The commit at the tip of each reference of a repository: real git and the simulator must print
//! them alike, and the store must find the one a name stands for as git itself does, a tag before a
//! branch of the same name and a local branch before a remote's.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::{Scratch, dated, initialized, reply, simulated, unborn};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::YardGit;
use yardlog_store::tips::TIPS;

/// A repository on `main` with a commit of its own at the tip of each of its branches: `feat/x`,
/// which tracks `origin/feat/x`, whose tip is another, and `develop` beside them.
fn branched(dir: &Scratch) -> PathBuf {
    let repo = initialized(dir, "repo");
    let commit = |at, message| {
        dated(
            &repo,
            at,
            &["commit", "--quiet", "--allow-empty", "-m", message],
        );
    };
    commit(1, "start");
    git(&repo, &["switch", "--quiet", "-c", "feat/x"]);
    commit(2, "pushed");
    git(&repo, &["update-ref", "refs/remotes/origin/feat/x", "HEAD"]);
    git(&repo, &["config", "remote.origin.url", "../origin"]);
    let fetched = "+refs/heads/*:refs/remotes/origin/*";
    git(&repo, &["config", "remote.origin.fetch", fetched]);
    git(&repo, &["config", "branch.feat/x.remote", "origin"]);
    git(
        &repo,
        &["config", "branch.feat/x.merge", "refs/heads/feat/x"],
    );
    commit(3, "not pushed");
    git(&repo, &["switch", "--quiet", "-c", "develop", "main"]);
    commit(4, "on develop");
    git(&repo, &["switch", "--quiet", "main"]);
    repo
}

/// The object `name` stands for in `repo`, as git finds it; none where it finds none.
fn found(repo: &Path, name: &str) -> Option<String> {
    let output = git_output(repo, &["rev-parse", "--verify", "--quiet", name]);
    let printed = String::from_utf8(output.stdout).unwrap();
    let id = printed.trim_end();
    (!id.is_empty()).then(|| id.to_owned())
}

/// The simulator, given the tips of the repository [`branched`] makes.
fn scripted(repo: &Path) -> GitScenario {
    let scenario = GitScenario::clean_on("main")
        .committed("tip", &[])
        .with_branch("develop")
        .tracking("feat/x", "origin/feat/x");
    ["main", "feat/x", "develop", "origin/feat/x"]
        .into_iter()
        .fold(scenario, |scenario, name| {
            scenario.at_tip(name, &found(repo, name).unwrap())
        })
}

/// Asserts that real git in `dir` and the simulator, as `scenario` scripts it, print the tips alike,
/// and gives what they printed.
fn printed_alike(dir: &Path, scenario: &GitScenario) -> String {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    let asked = |mut git: Command| git.arg("-C").arg(dir).args(TIPS).output().unwrap();
    let mut command = Command::new("git");
    simulator.apply(&mut command);
    let real = asked(real_git());
    assert_eq!(reply(&asked(command)), reply(&real));
    String::from_utf8(real.stdout).unwrap()
}

#[test]
fn the_simulator_prints_the_tip_of_each_branch_by_its_full_name_as_real_git_does() {
    let dir = Scratch::new();
    let repo = branched(&dir);
    let printed = printed_alike(&repo, &scripted(&repo));
    let names: Vec<&str> = (printed.lines())
        .filter_map(|line| line.split(' ').next())
        .collect();
    let expected = [
        "refs/heads/develop",
        "refs/heads/feat/x",
        "refs/heads/main",
        "refs/remotes/origin/feat/x",
    ];
    assert_eq!(names, expected);
    let (empty, outside) = (Scratch::new(), Scratch::new());
    let unborn_main = GitScenario::clean_on("main").orphan();
    assert_eq!(printed_alike(&unborn(&empty), &unborn_main), "");
    printed_alike(&outside.0, &GitScenario::outside_repository());
}

#[test]
fn the_store_finds_the_tip_a_name_stands_for_as_git_itself_does() {
    let dir = Scratch::new();
    let repo = branched(&dir);
    let plant = Scratch::new();
    let names = [
        "main",
        "develop",
        "feat/x",
        "heads/feat/x",
        "refs/heads/feat/x",
        "origin/feat/x",
        "remotes/origin/feat/x",
        "feat",
        "origin",
        "missing",
    ];
    let real = YardGit::from_command(real_git);
    for git in [&real, &simulated(&scripted(&repo), &plant.0)] {
        let tips = git.tips(&repo).unwrap();
        for name in names {
            assert_eq!(
                tips.of(name).map(str::to_owned),
                found(&repo, name),
                "{name}"
            );
        }
        assert_eq!(
            tips.of_branch("feat/x").map(str::to_owned),
            found(&repo, "feat/x")
        );
        assert_eq!(tips.of_branch("origin/feat/x"), None);
    }

    // A tag, a branch and a remote's branch of one name, and the branch a remote's HEAD names.
    git(&repo, &["tag", "develop", "main"]);
    git(
        &repo,
        &["update-ref", "refs/remotes/develop", "refs/heads/feat/x"],
    );
    let head = "refs/remotes/origin/HEAD";
    git(&repo, &["symbolic-ref", head, "refs/remotes/origin/feat/x"]);
    let tips = real.tips(&repo).unwrap();
    for name in ["develop", "heads/develop", "remotes/develop", "origin"] {
        let tip = tips.of(name).map(str::to_owned);
        assert!(tip.is_some(), "{name}");
        assert_eq!(tip, found(&repo, name), "{name}");
    }
    let branch = tips.of_branch("develop").map(str::to_owned);
    assert_eq!(branch, found(&repo, "refs/heads/develop"));
    assert_ne!(branch.as_deref(), tips.of("develop"));
}
