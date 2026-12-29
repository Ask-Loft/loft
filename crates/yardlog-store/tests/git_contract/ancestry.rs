//! The git contract of the calls with which Yard Client keeps the commit a revision names and asks
//! whether one commit holds another: real git in a scratch repository and the simulator scripted
//! with the commits real git made must answer them alike, byte for byte, and give the store the
//! same commits and answers.

use std::path::{Path, PathBuf};

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{IS_ANCESTOR, VERIFY, YardGit};

use super::{answered_alike, committed};
use crate::common::{Scratch, simulated};

/// A full commit id that names no commit of the repository.
const UNKNOWN: &str = "0123456789012345678901234567890123456789";

/// What real git prints for `args` in `repo`, without its last newline.
fn printed(repo: &Path, args: &[&str]) -> String {
    let output = git_output(repo, args);
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

/// The repository `committed` makes, with a second commit on `main` after its first: the directory
/// the calls run in, the ids of the first commit and of the second, and the id of the second's
/// tree.
fn two_commits(dir: &Scratch) -> (PathBuf, [String; 2], String) {
    let repo = committed(dir);
    let first = printed(&repo, &["rev-parse", "HEAD"]);
    git(
        &repo,
        &["commit", "--quiet", "--allow-empty", "-m", "second"],
    );
    let second = printed(&repo, &["rev-parse", "HEAD"]);
    let tree = printed(&repo, &["rev-parse", "HEAD^{tree}"]);
    (repo, [first, second], tree)
}

/// The simulator's [`two_commits`]: `main` and an abbreviation of the first commit name their
/// commits, and the first commit is held by the second and by itself, which does not hold the
/// second.
fn scripted([first, second]: &[String; 2]) -> GitScenario {
    GitScenario::clean_on("main")
        .naming("main", second)
        .naming(&first[..7], first)
        .ancestry(first, second, true)
        .ancestry(second, first, false)
        .ancestry(first, first, true)
}

#[test]
fn the_simulator_names_the_commit_of_a_revision_as_real_git_does() {
    let repository = Scratch::new();
    let (repo, commits, tree) = two_commits(&repository);
    let [first, second] = [commits[0].as_str(), commits[1].as_str()];
    let revisions = [
        ("main", Some(second)),
        (&first[..7], Some(first)),
        (first, Some(first)),
        (second, Some(second)),
        (UNKNOWN, None),
        ("nope", None),
        (tree.as_str(), None),
    ];
    let peeled: Vec<String> = (revisions.iter())
        .map(|(revision, _)| format!("{revision}^{{commit}}"))
        .collect();
    let calls: Vec<Vec<&str>> = (peeled.iter())
        .map(|peeled| VERIFY.into_iter().chain([peeled.as_str()]).collect())
        .collect();
    let replies = answered_alike(&repo, &scripted(&commits), &calls);
    for ((revision, commit), (code, out, _)) in revisions.iter().zip(replies) {
        match commit {
            Some(commit) => {
                assert_eq!(code, Some(0), "{revision}");
                assert_eq!(out, format!("{commit}\n").into_bytes(), "{revision}");
            }
            None => assert_eq!((code, out), (Some(1), Vec::new()), "{revision}"),
        }
    }
    let plant = Scratch::new();
    let simulator = simulated(&scripted(&commits), &plant.0);
    let real = YardGit::from_command(real_git);
    for (revision, commit) in revisions {
        let named = real.commit_of(&repo, revision).unwrap();
        assert_eq!(named.as_deref(), commit, "{revision}");
        assert_eq!(simulator.commit_of(&repo, revision).unwrap(), named);
    }
}

#[test]
fn the_simulator_says_whether_one_commit_holds_another_as_real_git_does() {
    let repository = Scratch::new();
    let (repo, commits, _) = two_commits(&repository);
    let [first, second] = [commits[0].as_str(), commits[1].as_str()];
    let pairs = [
        ((first, second), Some(0)),
        ((second, first), Some(1)),
        ((first, first), Some(0)),
        ((UNKNOWN, second), Some(128)),
        ((second, UNKNOWN), Some(128)),
        ((UNKNOWN, UNKNOWN), Some(128)),
    ];
    let calls: Vec<Vec<&str>> = (pairs.iter())
        .map(|((commit, of), _)| IS_ANCESTOR.into_iter().chain([*commit, *of]).collect())
        .collect();
    let replies = answered_alike(&repo, &scripted(&commits), &calls);
    for (((commit, of), code), (answered, _, message)) in pairs.iter().zip(replies) {
        assert_eq!(answered, *code, "{commit} {of}");
        if answered == Some(128) {
            let unknown = format!("fatal: Not a valid commit name {UNKNOWN}\n");
            assert_eq!(message, unknown, "{commit} {of}");
        }
    }
    let plant = Scratch::new();
    let simulator = simulated(&scripted(&commits), &plant.0);
    let real = YardGit::from_command(real_git);
    for ((commit, of), code) in pairs {
        let holds = real.holds_commit(&repo, commit, of).unwrap();
        assert_eq!(holds, code == Some(0), "{commit} {of}");
        assert_eq!(simulator.holds_commit(&repo, commit, of).unwrap(), holds);
    }
}
