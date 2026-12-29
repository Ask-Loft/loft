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
    let (head, tip, unknown) = ("c0".repeat(20), "b2".repeat(20), "3e".repeat(20));
    // HEAD names a commit, and the scenario holds `tip` by the pair it scripts.
    let scenario = (GitScenario::clean_on("feature").committed(&head, &[])).ancestry(
        &tip,
        "refs/remotes/origin/develop",
        true,
    );
    let named = format!("fatal: Not a valid commit name {unknown}\n");
    // The commit the scenario does not hold is the one named, first or second.
    for pair in [format!("HEAD {unknown}"), format!("{unknown} HEAD")] {
        let reply = answer(&scenario, &format!("merge-base --is-ancestor {pair}"));
        assert_eq!((reply.code, reply.stderr), (128, named.clone()), "{pair}");
    }
    // A branch with no commit holds none, so HEAD is the one named, as an object's name.
    let unborn =
        GitScenario::clean_on("feature").ancestry(&tip, "refs/remotes/origin/develop", true);
    let reply = answer(&unborn, &format!("merge-base --is-ancestor HEAD {tip}"));
    let head_named = "fatal: Not a valid object name HEAD\n".to_owned();
    assert_eq!((reply.code, reply.stderr), (128, head_named));
}
