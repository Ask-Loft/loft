//! The guards that hold a rebase or a merge of an Assembly's base where no local branch holds the
//! base and one remote's branch of its name does, as a start takes it, with git as the simulator
//! scripts it: the guard knows the base by the names and the commits of that remote-tracking
//! branch, as every read of the base takes it.

use serde_json::json;
use software_plant::GitScenario;

use super::guards::denial;
use super::{FETCHED, TIP};
use crate::common::served::served;
use crate::common::yard::Yard;
use crate::yard::assembly::{planned, work};

/// `git`, in which no local branch is named `develop` and the remote `origin` has it, as
/// `origin/develop`, which holds [`TIP`].
fn only_on_origin(git: GitScenario) -> GitScenario {
    let mut git = (git.with_config("remote.origin.url", "https://forge.example/shelf.git"))
        .with_remote_branch("origin/develop")
        .ancestry(TIP, FETCHED, true);
    let repository = git.repository.as_mut().expect("a repository");
    repository
        .yard
        .branches
        .retain(|branch| branch != "develop");
    git
}

#[test]
fn a_base_only_a_remote_holds_is_held_mid_task_by_the_name_and_the_commits_of_its_remote_branch() {
    let mut yard = planned(Yard::with_spec());
    yard.git = only_on_origin(yard.git.clone());
    let _served = served(&yard);
    let written = yard.write("s1", &json!([work("active")]).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let merge = format!("git merge {TIP}");
    for command in ["git rebase origin/develop", merge.as_str()] {
        let reason = denial(&yard, command).unwrap_or_else(|| panic!("not denied: {command}"));
        let named = [
            "`follow-base-mid-task`",
            "the task `work` (\"Build it\") is active",
        ];
        assert!(named.iter().all(|words| reason.contains(words)), "{reason}");
    }
}
