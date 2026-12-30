//! The git contract of where a branch stands against its base as git last fetched it (the Feature
//! "Follow the base"): the commits that base holds since the head left it, each with the files it
//! changed, how many they are, and whether one commit holds another. A history is built with real git in a scratch
//! repository, with fixed times, and the simulator is scripted with the commits real git made; the
//! two must answer each call alike, byte for byte, and give the store the same answers. No call
//! fetches: the simulator refuses any call it is not scripted for.

use std::path::{Path, PathBuf};

use software_plant::GitScenario;
use software_plant::git::{Changed, Made};
use software_plant::real_git::{git, real_git, setup_git};
use yardlog_store::base::Behind;
use yardlog_store::git::{COMMITS, COUNT, IS_ANCESTOR, VERIFY, YardGit};

use crate::common::{Scratch, rev, simulated};
use crate::git_contract::answered_alike;

/// A commit id that names no commit of the repository, as a merge not fetched yet.
const UNFETCHED: &str = "3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e";

/// Commits what the index holds in `repo` at `at` seconds, as `Plant`, with `subject`.
fn commit(repo: &Path, at: u64, subject: &str) {
    let date = format!("@{at} +0000");
    let output = setup_git()
        .arg("-C")
        .arg(repo)
        .args(["commit", "--quiet", "--allow-empty", "-m", subject])
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

/// A history in `dir/repo` whose base `main` moved since `feature` left it, as last fetched:
/// `main` holds `start`, `origin/main`, which `main` tracks, holds `fetched` past it and then
/// `moved`, which changes `shelf.txt`; `feature` left `origin/main` at `fetched`, holds `work` and
/// is checked out; and `alone`, a local branch that tracks none, holds `start`.
fn moved_history(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/README.md", "start\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    commit(&repo, 1_700_000_000, "start");
    git(
        &repo,
        &["remote", "add", "origin", "https://forge.example/shelf.git"],
    );
    commit(&repo, 1_700_000_100, "fetched");
    git(&repo, &["switch", "--quiet", "-c", "feature"]);
    commit(&repo, 1_700_000_200, "work");
    git(&repo, &["switch", "--quiet", "main"]);
    dir.put("repo/shelf.txt", "a shelf\nof books\n");
    git(&repo, &["add", "."]);
    commit(&repo, 1_700_000_300, "moved");
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo,
        &["branch", "--quiet", "--set-upstream-to=origin/main", "main"],
    );
    git(&repo, &["switch", "--quiet", "feature"]);
    git(&repo, &["branch", "--quiet", "--force", "main", "HEAD~2"]);
    git(&repo, &["branch", "--quiet", "alone", "HEAD~2"]);
    repo
}

/// The commit `revision` names in `repo`, made at `at` seconds with `subject`, as `git log`
/// gives it, changing `changed`.
fn made(repo: &Path, (revision, at, subject): (&str, u64, &str), changed: Vec<Changed>) -> Made {
    Made {
        commit: rev(repo, revision),
        author: "Plant".to_owned(),
        email: "plant@example.invalid".to_owned(),
        at,
        subject: subject.to_owned(),
        changed,
    }
}

/// The simulator's scenario for the history real git made in `repo` by [`moved_history`].
fn moved_scripted(repo: &Path) -> GitScenario {
    let (start, fetched) = (rev(repo, "main"), rev(repo, "feature~1"));
    let shelf = Changed {
        path: "shelf.txt".to_owned(),
        added: Some(2),
        removed: Some(0),
    };
    let moved = made(repo, ("origin/main", 1_700_000_300, "moved"), vec![shelf]);
    GitScenario::clean_on("feature")
        .made(made(repo, ("main", 1_700_000_000, "start"), Vec::new()))
        .made(made(
            repo,
            ("feature~1", 1_700_000_100, "fetched"),
            Vec::new(),
        ))
        .made(made(repo, ("feature", 1_700_000_200, "work"), Vec::new()))
        .with_config("remote.origin.url", "https://forge.example/shelf.git")
        .tracking("main", "origin/main")
        .with_branch("alone")
        .base("refs/remotes/origin/main", &fetched)
        .base("refs/heads/alone", &start)
        .logging(&format!("{fetched}..refs/remotes/origin/main"), &[moved])
        .logging(&format!("{start}..refs/heads/alone"), &[])
        .ancestry(&fetched, "HEAD", true)
        .ancestry(&rev(repo, "origin/main"), "HEAD", false)
}

#[test]
fn the_simulator_answers_the_log_of_a_moved_base_and_whether_a_commit_holds_another_as_git_does() {
    let repository = Scratch::new();
    let repo = moved_history(&repository);
    let (start, fetched, tip) = (
        rev(&repo, "main"),
        rev(&repo, "feature~1"),
        rev(&repo, "origin/main"),
    );
    // A commit holds itself.
    let scenario = moved_scripted(&repo).ancestry(&fetched, &fetched, true);
    let log = |range: String| -> Vec<String> {
        (COMMITS.iter().map(|part| (*part).to_owned()))
            .chain([range])
            .collect()
    };
    let count = |range: String| -> Vec<String> {
        (COUNT.iter().map(|part| (*part).to_owned()))
            .chain([range])
            .collect()
    };
    let calls = [
        log(format!("{fetched}..refs/remotes/origin/main")),
        log(format!("{start}..refs/heads/alone")),
        count(format!("{fetched}..refs/remotes/origin/main")),
        count(format!("{start}..refs/heads/alone")),
    ];
    answered_alike(&repo, &scenario, &calls);
    // Whether the second commit holds the first; git names a commit it does not hold, first or
    // second, as no valid commit name, and a branch that does not exist as no valid object name.
    let unknown = format!("fatal: Not a valid commit name {UNFETCHED}\n");
    let no_branch = "fatal: Not a valid object name nope\n";
    let pairs = [
        ([fetched.as_str(), "HEAD"], 0, ""),
        ([tip.as_str(), "HEAD"], 1, ""),
        ([fetched.as_str(), fetched.as_str()], 0, ""),
        ([UNFETCHED, "HEAD"], 128, unknown.as_str()),
        (["HEAD", UNFETCHED], 128, unknown.as_str()),
        ([fetched.as_str(), UNFETCHED], 128, unknown.as_str()),
        (["nope", "HEAD"], 128, no_branch),
    ];
    let calls: Vec<Vec<&str>> = (pairs.iter())
        .map(|(pair, ..)| IS_ANCESTOR.iter().chain(pair).copied().collect())
        .collect();
    let replies = answered_alike(&repo, &scenario, &calls).replies;
    for ((pair, code, said), (answered, _, message)) in pairs.iter().zip(replies) {
        assert_eq!(answered, Some(*code), "{pair:?}");
        assert_eq!(message, *said, "{pair:?}");
    }
}

/// Where a branch stands against three bases, how many commits behind each it is, and whether its
/// head holds four commits.
type Learned = ([Option<Behind>; 3], [Option<u64>; 3], [bool; 4]);

/// Where the branch stands against `main`, `alone` and a branch that does not exist, each as git
/// last fetched it, and how many commits behind it each is; and whether its head holds the commit
/// it left `main` at, `main`'s tip, a commit not fetched and a branch that does not exist.
fn learned(git: &YardGit, dir: &Path) -> Learned {
    let behind = |base| git.behind(dir, base).unwrap();
    let behind_by = |base| git.behind_by(dir, base).unwrap();
    let (fetched, tip) = (rev(dir, "feature~1"), rev(dir, "origin/main"));
    let holds = |commit: &str| git.holds_commit(dir, commit, "HEAD").unwrap();
    (
        [behind("main"), behind("alone"), behind("nope")],
        [behind_by("main"), behind_by("alone"), behind_by("nope")],
        [
            holds(&fetched),
            holds(&tip),
            holds(UNFETCHED),
            holds("nope"),
        ],
    )
}

#[test]
fn the_store_learns_the_same_move_of_a_base_as_last_fetched_from_the_simulator_and_real_git() {
    let repository = Scratch::new();
    let repo = moved_history(&repository);
    let plant = Scratch::new();
    let real = learned(&YardGit::from_command(real_git), &repo);
    let simulated = learned(&simulated(&moved_scripted(&repo), &plant.0), &repo);
    assert_eq!(simulated, real);
    let ([main, alone, nope], counted, holds) = real;
    // The count is the number of commits the move holds, read with no file.
    assert_eq!(counted, [Some(1), Some(0), None]);
    // `main` tracks `origin/main`, so the move is read from what was last fetched of it.
    let main = main.unwrap();
    assert_eq!(main.base, "refs/remotes/origin/main");
    assert_eq!(main.merge_base, rev(&repo, "feature~1"));
    let subjects: Vec<&str> = main.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["moved"]);
    assert_eq!(main.commits[0].files[0].path, "shelf.txt");
    assert_eq!(main.tip, rev(&repo, "origin/main"));
    // `alone` tracks nothing, so the local branch is the base; it holds nothing the head lacks.
    let alone = alone.unwrap();
    assert_eq!(alone.base, "refs/heads/alone");
    assert!(alone.commits.is_empty(), "{alone:?}");
    assert_eq!(alone.tip, rev(&repo, "main"));
    assert_eq!(nope, None);
    assert_eq!(holds, [true, false, false, false]);
}

#[test]
fn the_store_resolves_each_name_of_a_commit_to_the_same_full_id_from_the_simulator_and_real_git() {
    let repository = Scratch::new();
    let repo = moved_history(&repository);
    git(&repo, &["tag", "shelved", "main"]);
    let (start, fetched, tip) = (
        rev(&repo, "main"),
        rev(&repo, "feature~1"),
        rev(&repo, "origin/main"),
    );
    let short = &fetched[..12];
    let scenario = moved_scripted(&repo)
        .naming("origin/main", &tip)
        .naming("main", &start)
        .naming("shelved", &start)
        .naming(short, &fetched);
    // A tree's full id names no commit.
    let tree = rev(&repo, "HEAD^{tree}");
    let names = [
        "origin/main",
        "main",
        "shelved",
        short,
        tip.as_str(),
        "nope",
        UNFETCHED,
        tree.as_str(),
    ];
    let calls: Vec<Vec<String>> = (names.iter())
        .map(|name| {
            let peeled = format!("{name}^{{commit}}");
            (VERIFY.iter().map(|part| (*part).to_owned()))
                .chain([peeled])
                .collect()
        })
        .collect();
    let alike = answered_alike(&repo, &scenario, &calls);
    // A tree names no commit, and a word git would read as an option is not asked of it.
    let resolved = |git: &YardGit| -> Vec<Option<String>> {
        (names.into_iter().chain(["HEAD^{tree}", "--all"]))
            .map(|name| git.commit_of(&repo, name).unwrap())
            .collect()
    };
    let real = resolved(&YardGit::from_command(real_git));
    assert_eq!(resolved(&alike.simulator), real);
    let (tip, start, fetched) = (Some(tip.clone()), Some(start), Some(fetched.clone()));
    let commits = [
        tip.clone(),
        start.clone(),
        start,
        fetched,
        tip,
        None,
        None,
        None,
        None,
        None,
    ];
    assert_eq!(real, commits);
}

/// A history in `dir/repo` whose `main` tracks `team/origin/main`, a branch of the remote
/// `team/origin`, whose name holds a slash as git lets it.
fn slashed_history(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/README.md", "start\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    commit(&repo, 1_700_000_000, "start");
    let url = "https://forge.example/shelf.git";
    git(&repo, &["remote", "add", "team/origin", url]);
    git(
        &repo,
        &["update-ref", "refs/remotes/team/origin/main", "HEAD"],
    );
    let upstream = "--set-upstream-to=team/origin/main";
    git(&repo, &["branch", "--quiet", upstream, "main"]);
    repo
}

#[test]
fn a_base_that_tracks_a_branch_of_a_remote_whose_name_holds_a_slash_is_read_as_last_fetched() {
    let repository = Scratch::new();
    let repo = slashed_history(&repository);
    let real = YardGit::from_command(real_git).fetched_base(&repo, "main");
    assert_eq!(real.unwrap(), "refs/remotes/team/origin/main");
    let scripted = GitScenario::clean_on("main")
        .with_config("remote.team/origin.url", "https://forge.example/shelf.git")
        .tracking("main", "team/origin/main");
    let plant = Scratch::new();
    let simulated = simulated(&scripted, &plant.0).fetched_base(&repo, "main");
    assert_eq!(simulated.unwrap(), "refs/remotes/team/origin/main");
}
