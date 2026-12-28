//! What a stopped merge of the base carries besides its conflicts, through the Claude Yard hook with
//! git as the simulator scripts it: at Specify an agent in `spec` edits a file outside `spec/` that
//! the merge changes against the commit checked out, though git holds it as merged, and a new file
//! beside it, while an existing file beside it and any other file stay refused as before; and
//! continuing the merge with them staged beside the files under `spec/` goes through, at Specify as
//! at QA.

use std::fs;

use super::at_qa;
use super::guards::{conflicted, denial, edit_denial, merging_base, spec_edit_heard};
use crate::common::served::served;
use crate::common::yard::Yard;
use crate::yard::assembly::specifying;

/// A test file both sides grew, which the merge changes and git holds as merged.
const GROWN: &str = "crates/shelf/tests/files.rs";

/// A new file beside [`GROWN`], into which the agent splits it.
const SPLIT: &str = "crates/shelf/tests/more.rs";

/// A file beside [`GROWN`] that the merge leaves as it is.
const KEPT: &str = "crates/shelf/tests/kept.rs";

/// `yard`, stopped in a merge of the base with a conflict in a spec file, which changes [`GROWN`],
/// its tree holding [`KEPT`].
fn stopped(mut yard: Yard) -> Yard {
    yard.git = conflicted(merging_base(yard.git.clone())).with("M ", GROWN);
    let kept = yard.scratch.0.join(KEPT);
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, "// Kept as it is.\n").unwrap();
    yard
}

#[test]
fn at_specify_while_a_merge_of_the_base_is_stopped_the_code_files_it_changes_and_new_ones_beside_them_are_edited_in_spec()
 {
    let yard = stopped(specifying(Yard::with_spec()));
    let served = served(&yard);
    spec_edit_heard(&yard, &served, "e1");
    for path in [GROWN, SPLIT] {
        assert_eq!(edit_denial(&yard, path), None, "{path}");
    }
    for path in [KEPT, "src/lend.rs"] {
        let denied = edit_denial(&yard, path);
        assert!(
            (denied.as_deref()).is_some_and(|denied| denied.contains("`code-in-spec`")),
            "{path}: {denied:?}"
        );
    }
    assert_eq!(denial(&yard, &format!("git add {GROWN} {SPLIT}")), None);
}

#[test]
fn continuing_a_stopped_merge_of_the_base_with_the_files_it_changes_staged_beside_spec_files_is_not_refused()
 {
    for yard in [stopped(specifying(Yard::with_spec())), stopped(at_qa())] {
        let served = served(&yard);
        spec_edit_heard(&yard, &served, "e1");
        assert_eq!(edit_denial(&yard, GROWN), None);
        for command in [
            format!("git add spec/ {GROWN} {SPLIT} && git merge --continue"),
            "git commit --no-edit".to_owned(),
        ] {
            assert_eq!(denial(&yard, &command), None, "{command}");
        }
    }
}
