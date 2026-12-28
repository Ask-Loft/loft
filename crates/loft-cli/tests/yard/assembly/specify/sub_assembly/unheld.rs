//! A sub-assembly's part while no commit of the main's branch holds the state root of the main's
//! approved spec diff, as between the person's approval and the main's commit of `spec/`: a
//! `spec-change` view passes nothing and names no node, and its comparison says which branch and
//! state root it waits for and when the main goes back to Specify instead; the brief at Specify
//! says so. Once the main commits `spec/` at that state, the next view is compared with the part
//! as that commit holds it, with no return of the main and no new approval.

use serde_json::json;

use super::{
    MAIN, at_once, committing_spec, document, main_planned, path, pinned_root, read, run,
    sub_started, viewed, write_in,
};
use crate::common::base::COMMIT;

#[test]
fn a_view_recorded_before_the_main_commits_its_approved_state_passes_nothing_and_says_what_it_waits_for()
 {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let uncommitted = committing_spec(git.clone(), COMMIT, &[]);
    at_once(&sub);
    let (code, written) = write_in(&yard, &uncommitted, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let part = &written["part"];
    assert_eq!(part["holds"], false, "{part}");
    assert_eq!(
        part.get("differs"),
        None,
        "no node is named as differing: {part}"
    );
    let says = part["says"].as_str().unwrap();
    let root = pinned_root(&yard);
    for words in [
        &format!("No commit of the main's branch `{MAIN}` holds the state root `{root}`"),
        "the gate spec approved stays unpassed",
        "as after a rebase that brought a change of `spec/` from the base",
        "send the main Assembly back to Specify",
    ] {
        assert!(says.contains(words), "{words}: {says}");
    }
    let assembly = &read(&yard, &uncommitted, &sub)["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify", "{assembly}");
    assert_eq!(assembly["gates"][1].get("passed"), None, "{assembly}");
    // The main commits its `spec/` at the approved state: the next view is compared and holds.
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view-2"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}), "{written}");
    assert_eq!(
        read(&yard, &git, &sub)["yardLog"]["assembly"]["station"],
        "build"
    );
    let main = &yard.read("s1", &[])["yardLog"]["assembly"];
    assert_eq!(main["returns"], json!([]), "{main}");
    assert_eq!(main["pins"].as_array().map(Vec::len), Some(1), "{main}");
}

#[test]
fn the_brief_at_specify_says_that_no_commit_of_the_main_s_branch_holds_its_approved_state_yet() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let uncommitted = committing_spec(git, COMMIT, &[]);
    let tree = path(&sub);
    let output = run(
        &yard,
        &uncommitted,
        &["assembly", "brief", "--session", "s1", "--tree", &tree],
    );
    let text = document("assembly-brief", &output)["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let root = pinned_root(&yard);
    let unheld = format!(
        "pinned at the state root `{root}`, which no commit of the main's branch `{MAIN}` holds \
         yet"
    );
    assert!(text.contains(&unheld), "{text}");
}
