//! The git contract of Yard Client's calls run outside any repository: real git in a scratch
//! directory and the simulator scripted with no repository must answer each alike, byte for byte,
//! with git's `not a git repository` message, except the reads of git's configuration, which git
//! answers from the person's and the system's configuration there too.

use software_plant::GitScenario;
use software_plant::git::NOT_A_REPOSITORY;
use yardlog_store::git::{
    ADDED, CONFIG_BOOL, CONFIG_GET, IS_ANCESTOR, REFLOG, REFLOG_TIMES, REMOTE_BRANCHES, SHOW_REF,
    VERIFY, WORKTREE_LIST,
};

use super::answered_alike;
use crate::common::Scratch;

/// A full commit id, which names no commit outside a repository.
const COMMIT: &str = "0123456789012345678901234567890123456789";

/// Each call of the worktrees, the reflogs, the remote-tracking branches, the commits that added a
/// path, whether one commit holds another and the commit a revision names, then the two reads of
/// git's configuration.
fn calls() -> Vec<Vec<&'static str>> {
    let ended = |call: &[&'static str], operands: &[&'static str]| {
        call.iter().chain(operands).copied().collect::<Vec<_>>()
    };
    vec![
        WORKTREE_LIST.to_vec(),
        ended(&REFLOG, &["HEAD", "--"]),
        ended(&REFLOG_TIMES, &["HEAD", "--"]),
        ended(&REFLOG_TIMES, &["refs/heads/main", "--"]),
        ended(&SHOW_REF, &["refs/remotes/origin/main"]),
        REMOTE_BRANCHES.to_vec(),
        ended(&ADDED, &["--", ".yard/main/yardlog.yaml"]),
        ended(&IS_ANCESTOR, &[COMMIT, COMMIT]),
        ended(&VERIFY, &["main^{commit}"]),
        ended(&CONFIG_BOOL, &["loft.yard"]),
        ended(&CONFIG_GET, &["user.name"]),
    ]
}

#[test]
fn outside_a_repository_each_call_fails_as_real_git_fails_it_but_the_reads_of_the_configuration() {
    let outside = Scratch::new();
    let calls = calls();
    let replies = answered_alike(&outside.0, &GitScenario::outside_repository(), &calls);
    let (others, reads) = replies.split_at(calls.len() - 2);
    for (call, answered) in calls.iter().zip(others) {
        let refused = (Some(128), Vec::new(), NOT_A_REPOSITORY.to_owned());
        assert_eq!(*answered, refused, "git {call:?}");
    }
    assert_eq!(
        reads.to_vec(),
        vec![(Some(1), Vec::new(), String::new()); 2]
    );
}
