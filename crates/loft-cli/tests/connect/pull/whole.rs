//! `loft pull` where the head and the tree both changed a file that merges as one value: the pull
//! names each such file and writes nothing, and goes through once the tree's own change to each
//! is undone.

use std::fs;

use loftspec::paths::SpecPath;
use software_plant::remote::RemoteScenario;

use crate::common::base::COMPANIONS;
use crate::common::remote::connected::{Connected, connected};
use crate::common::remote::signed_in::document;
use crate::common::remote::spec;
use crate::common::tree;
use crate::connect::pull::{BODY, PRODUCT, published_after, pull};

/// A repository at state 2, connected to a remote whose head adds the files the tree adds too,
/// with other contents.
fn apart() -> Connected {
    let run = connected(2, 2, RemoteScenario::accepting);
    let mut files = spec(&run.history.states[1].files);
    for (path, theirs, ours) in COMPANIONS {
        files.insert(SpecPath::new(path), theirs.into());
        fs::write(run.scratch.file(path), ours).unwrap();
    }
    let mut states = run.history.states.clone();
    states.push(published_after(&states[1], &files));
    let key = run.history.key.clone();
    run.serving(RemoteScenario::accepting(&key).holding("Reading List", states))
}

#[test]
fn a_head_and_a_tree_that_changed_files_taken_whole_apart_are_refused_naming_each_of_them() {
    let run = apart();
    let (before, lock) = (tree(&run.scratch.0), run.lock());
    let output = pull(&run.scratch, &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let message = Connected::message(&output);
    for (path, ..) in COMPANIONS {
        assert!(message.contains(&format!("spec/{path}")), "{message}");
    }
    assert_eq!(tree(&run.scratch.0), before);
    assert_eq!(run.lock(), lock);
}

#[test]
fn a_pull_refused_over_a_file_taken_whole_goes_through_once_the_tree_s_change_to_it_is_undone() {
    let run = apart();
    run.scratch.edit(
        PRODUCT,
        BODY,
        "Keeps the books a reader means to read next.",
    );
    assert_eq!(pull(&run.scratch, &[]).status.code(), Some(1));
    // Merged by hand, a file is neither the lock's nor the head's, so the pull still refuses it.
    let (declaration, _, ours) = COMPANIONS[1];
    let merged = format!("{ours}  - name: search\n");
    fs::write(run.scratch.file(declaration), &merged).unwrap();
    let refused = pull(&run.scratch, &[]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let message = Connected::message(&refused);
    assert!(message.contains("spec/berth.yaml"), "{message}");
    for (path, ..) in COMPANIONS {
        fs::remove_file(run.scratch.file(path)).unwrap();
    }
    let output = pull(&run.scratch, &[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(document(&output)["outcome"], "pulled");
    for (path, theirs, _) in COMPANIONS {
        assert_eq!(fs::read_to_string(run.scratch.file(path)).unwrap(), theirs);
    }
    let product = fs::read_to_string(run.scratch.file(PRODUCT)).unwrap();
    assert!(
        product.contains("means to read next."),
        "the tree's other change is kept"
    );
    fs::write(run.scratch.file(declaration), &merged).unwrap();
    let published = run.publish();
    assert_eq!(
        document(&published)["outcome"],
        "published",
        "{published:?}"
    );
}
