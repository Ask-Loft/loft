//! The git contract of Yard Client's calls run outside any repository, beside those the case
//! "outside a repository" asks: real git in a scratch directory and the simulator scripted with no
//! repository must answer each alike, byte for byte, with git's `not a git repository` message,
//! except the reads of git's configuration, which git answers from the person's and the system's
//! configuration there too.

use software_plant::GitScenario;
use software_plant::git::NOT_A_REPOSITORY;
use yardlog_store::git::{
    ADDED, CONFIG_BOOL, CONFIG_GET, IS_ANCESTOR, REFLOG_TIMES, VERIFY, WORKTREE_LIST,
};

use super::{Reply, answered_alike};
use crate::common::{Scratch, UNKNOWN};

/// `call` followed by `operands`.
fn ended(call: &[&'static str], operands: &[&'static str]) -> Vec<&'static str> {
    call.iter().chain(operands).copied().collect()
}

#[test]
fn outside_a_repository_each_call_fails_as_real_git_fails_it_but_the_reads_of_the_configuration() {
    let outside = Scratch::new();
    let refused: Reply = (Some(128), Vec::new(), NOT_A_REPOSITORY.to_owned());
    let unset: Reply = (Some(1), Vec::new(), String::new());
    // The worktrees, the reflogs with their times, the commits that added a path, whether one
    // commit holds another and the commit a revision names; then the two reads of the
    // configuration, which name nothing the person or the system sets.
    let expected = [
        (WORKTREE_LIST.to_vec(), &refused),
        (ended(&REFLOG_TIMES, &["HEAD", "--"]), &refused),
        (ended(&REFLOG_TIMES, &["refs/heads/main", "--"]), &refused),
        (ended(&ADDED, &["--", ".yard/main/yardlog.yaml"]), &refused),
        (ended(&IS_ANCESTOR, &[UNKNOWN, UNKNOWN]), &refused),
        (ended(&VERIFY, &["main^{commit}"]), &refused),
        (ended(&CONFIG_BOOL, &["loft.yard"]), &unset),
        (ended(&CONFIG_GET, &["user.name"]), &unset),
    ];
    let calls: Vec<Vec<&str>> = expected.iter().map(|(call, _)| call.clone()).collect();
    let scenario = GitScenario::outside_repository();
    let replies = answered_alike(&outside.0, &scenario, &calls).replies;
    for ((call, expected), answered) in expected.iter().zip(replies) {
        assert_eq!(answered, **expected, "git {call:?}");
    }
}
