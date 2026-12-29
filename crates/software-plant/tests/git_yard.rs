//! The git simulator answers the calls with which Yard Client asks whether one commit holds
//! another, `merge-base --is-ancestor`, as git does for a pair its scenario does not give.

use software_plant::GitScenario;
use software_plant::git::Reply;

fn args(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

fn answer(scenario: &GitScenario, line: &str) -> Reply {
    scenario.answer(&args(line))
}

#[test]
fn an_unscripted_is_ancestor_pair_never_names_head_as_a_commit_git_does_not_hold_once_head_has_one()
{
    let (head, tip, other) = ("c0".repeat(20), "b2".repeat(20), "a1".repeat(20));
    // HEAD names a commit, and the scenario holds `tip` and `other` by the pairs it scripts.
    let scenario = (GitScenario::clean_on("feature").committed(&head, &[]))
        .ancestry(&tip, "refs/remotes/origin/develop", true)
        .ancestry(&other, "HEAD", true);
    let reply = answer(&scenario, &format!("merge-base --is-ancestor {tip} HEAD"));
    assert_eq!(reply.code, 128);
    assert_ne!(reply.stderr, "fatal: Not a valid commit name HEAD\n");
    // A commit the scenario does not hold is the one named.
    let unknown = "3e".repeat(20);
    let reply = answer(
        &scenario,
        &format!("merge-base --is-ancestor HEAD {unknown}"),
    );
    let named = format!("fatal: Not a valid commit name {unknown}\n");
    assert_eq!((reply.code, reply.stderr), (128, named));
}
