use std::fs;
use std::path::{Path, PathBuf};

use software_plant::GitScenario;
use yardlog::write::start::{Start, start};
use yardlog::{Actor, Agent, Key, Time, YardLog};
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place, YardStoreError};

use super::{Branch, hold_to};
use crate::yard::args::Beyond;
use crate::yard::failure::Failure;

/// A directory of its own under the temporary one.
fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!("loft-branch-{}", Key::mint()))
}

/// The worktree at `dir`, in which there is no repository, as git once said it is on `feat/x`.
fn place(dir: &Path) -> Place {
    Place {
        tree: dir.to_owned(),
        branch: Some("feat/x".to_owned()),
        checked_out: Some("feat/x".to_owned()),
        common_dir: dir.join(".git"),
        git_yard: dir.join(".git").join("yard"),
    }
}

/// The Yard Log of `feat/x` in the worktree whose top is `dir`, `git` answering for git.
fn on_feature(dir: &Path, git: YardGit) -> Branch {
    let Ok(branch) = Branch::at(git, place(dir), Beyond { port: 7411 }) else {
        panic!("the branch's Yard Log is found");
    };
    branch
}

#[test]
fn the_branch_named_is_held_against_the_place_given_as_git_said_it_and_git_is_not_asked_again() {
    let dir = Path::new("/work/shelf");
    assert!(hold_to(&place(dir), Some("feat/x")).is_ok());
    // Taken as on another branch, the worktree is still on the one git said.
    for place in [place(dir), place(dir).on("feat/y")] {
        let message = hold_to(&place, Some("feat/y"))
            .map_err(Failure::message)
            .expect_err("another branch is refused");
        assert!(
            message.contains("on the branch `feat/x`, not on `feat/y`"),
            "{message}"
        );
    }
}

#[test]
fn a_merge_no_one_can_be_named_to_record_is_left_for_later_and_any_other_failure_stops() {
    let (dir, plant) = (scratch(), scratch());
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&plant).unwrap();
    let at = Time::from_unix_seconds(1_792_670_400).unwrap();
    let assembly = Start {
        branch: "feat/x".to_owned(),
        base: "develop".to_owned(),
        name: None,
        at,
        agent: Agent::main("session-a"),
        head: Some("h1".to_owned()),
    };
    let mut log = start(&assembly).unwrap().0;
    let (root, key) = (".yard/feat/x/yardlog.yaml", log.root.key.to_string());
    let git = GitScenario::clean_on("feat/x")
        .committed("h1", &[])
        .holding("develop", root, &key)
        .bringing("develop", root, &key, ("5e5e5e5", 1_792_674_000))
        .install(&plant);
    let branch = on_feature(&dir, YardGit::from_command(move || git.git()));
    let nameless = || Err(Failure::one(Failure::NO_PERSON, "git names no person"));
    let mut opened = |unsettled: bool, actor: fn() -> Result<Actor, Failure>| {
        log.root.unsettled_since = unsettled.then_some(1);
        let kept = log.clone();
        let written = branch
            .store
            .update(|_| Ok::<_, YardStoreError>((kept.clone(), ())));
        written.unwrap();
        let held = branch.open(at, actor);
        let Ok(Held::Log(read)) = branch.store.read() else {
            panic!("Yard Log is still held");
        };
        // The lineage it also carries is the machine's, not a file's of Yard Log.
        assert_eq!((read.root, read.stages), (kept.root, kept.stages));
        held.map(|_| ()).map_err(Failure::message)
    };
    let left = opened(false, nameless);
    let stopped = opened(false, || Err(Failure::one("git", "git failed")));
    let unsettled = opened(true, nameless);
    fs::remove_dir_all(&dir).ok();
    fs::remove_dir_all(&plant).ok();
    assert_eq!(left, Ok(()), "the base branch shows the merge all the same");
    assert_eq!(stopped, Err("git failed".to_owned()));
    assert_eq!(unsettled, Err("git names no person".to_owned()));
}

#[test]
fn yard_log_removed_while_it_is_settled_is_found_absent() {
    let dir = scratch();
    let branch = on_feature(&dir, YardGit::default());
    let at = Time::from_unix_seconds(1_792_670_400).unwrap();
    let agent = Agent::main("session-a");
    branch
        .store
        .update(|_| {
            let mut log = YardLog::open("feat/x", "develop", at, agent.clone());
            log.root.unsettled_since = Some(0);
            Ok::<_, YardStoreError>((log, ()))
        })
        .unwrap();
    let folder = branch.store.folder();
    let held = branch.open(at, || {
        // Between the read and the settling, a checkout or `git clean` removes the folder.
        fs::remove_dir_all(&folder).unwrap();
        Ok(Actor::Agent(agent.clone()))
    });
    let written = folder.exists();
    fs::remove_dir_all(&dir).ok();
    assert!(matches!(held, Ok(Held::Absent)));
    assert!(!written, "nothing is written");
}
