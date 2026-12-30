//! `loft pull` and `spec/lint.yaml`. A pull of an earlier state or a draft is written only over the
//! file as it was published, which a lock that names no state view does not pin, so the state the
//! lock names tells. A pull of the head merges the file as the merge driver does.

use std::collections::BTreeMap;
use std::fs;

use loftspec::paths::{LINT, SpecPath};
use serde_json::json;
use software_plant::BrowserScenario;
use software_plant::http::{Response, Server};
use software_plant::remote::{RemoteScenario, StoredState, TOKEN, document_address};

use crate::common::remote::connected::{Connected, connected, written_lock};
use crate::common::remote::signed_in::place;
use crate::common::remote::{Always, signed_in, spec};
use crate::common::tree;
use crate::connect::pull::{PRODUCT, calls, published_after, pull};

const PUBLISHED: &str = "rules:\n  - rule: LQ-005\n    enabled: false\n";
const CHANGED: &str = "rules:\n  - rule: LQ-007\n    enabled: false\n";

/// What is pulled over the tree: an earlier state, the state the lock names, and a draft.
const PULLS: [[&str; 2]; 3] = [
    ["--sequence", "1"],
    ["--sequence", "2"],
    ["--branch", "feat/x"],
];

/// The earlier state and the draft, each with the path the remote is asked for it at.
const WRITTEN: [([&str; 2], &str); 2] = [
    (["--sequence", "1"], "/states/1"),
    (["--branch", "feat/x"], "/drafts/feat%2Fx"),
];

/// A repository at state 2 of the Reading List, connected to a remote that holds both states and
/// a draft without a lint configuration. State 2 holds `published` as its own, under a lock that
/// names no state view, as a `loft` that knew none published it, and the tree holds `held`.
fn at_an_unpinned(published: Option<&str>, held: Option<&str>) -> Connected {
    at_a_second(held, |files| {
        if let Some(lint) = published {
            files.insert(format!("spec/{LINT}"), lint.to_owned());
        }
    })
}

/// [`at_an_unpinned`], with `edit` made to the files of state 2 at the remote.
fn at_a_second(held: Option<&str>, edit: impl FnOnce(&mut BTreeMap<String, String>)) -> Connected {
    let run = connected(2, 2, RemoteScenario::accepting);
    let mut states = run.history.states.clone();
    let draft = states[1].files.clone();
    assert!(states[1].lock.get("stateView").is_none());
    edit(&mut states[1].files);
    if let Some(lint) = held {
        fs::write(run.scratch.file(LINT), lint).unwrap();
    }
    let key = run.history.key.clone();
    run.serving(
        RemoteScenario::accepting(&key)
            .holding("Reading List", states)
            .draft("feat/x", draft),
    )
}

/// The state published after `previous` from its files and `lint` as its lint configuration.
fn adding(lint: &str, previous: &StoredState) -> StoredState {
    let mut files = spec(&previous.files);
    files.insert(SpecPath::new(LINT), lint.into());
    published_after(previous, &files)
}

/// Each of [`PULLS`] is refused over the tree of `run`, as over any other change, and writes
/// nothing. The refusal says that `what` is not the lock's.
fn refused_over_the_change(run: &Connected, what: &str) {
    let before = tree(&run.scratch.0);
    let lock = run.lock();
    for args in PULLS {
        let output = pull(&run.scratch, &args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        let message = Connected::message(&output);
        assert!(message.starts_with(what), "{message}");
        assert!(message.contains("would overwrite changes"), "{message}");
        assert_eq!(tree(&run.scratch.0), before, "{args:?}");
        assert_eq!(run.lock(), lock, "{args:?}");
    }
}

#[test]
fn a_pull_is_refused_over_a_lint_configuration_added_since_the_lock_and_leaves_it() {
    let run = at_an_unpinned(None, Some(CHANGED));
    refused_over_the_change(&run, "spec/lint.yaml");
}

#[test]
fn a_pull_is_refused_over_a_lint_configuration_changed_since_the_lock_and_leaves_it() {
    let run = at_an_unpinned(Some(PUBLISHED), Some(CHANGED));
    refused_over_the_change(&run, "spec/lint.yaml");
}

#[test]
fn a_pull_is_written_over_a_lint_configuration_the_lock_does_not_pin_as_it_was_published() {
    for (args, asked) in WRITTEN {
        let run = at_an_unpinned(Some(PUBLISHED), Some(PUBLISHED));
        let output = pull(&run.scratch, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(!run.scratch.file(LINT).exists(), "{args:?}");
        assert_eq!(calls(&run), ["/head", "/states/2", asked]);
    }
}

#[test]
fn a_pull_is_refused_over_a_lint_configuration_rid_of_a_tab_that_an_older_version_published() {
    // A tab before a value was a part of it, and is now an error.
    let published = PUBLISHED.replace(": LQ", ": \tLQ");
    let run = at_an_unpinned(Some(&published), Some(PUBLISHED));
    refused_over_the_change(&run, "spec/lint.yaml");
}

#[test]
fn a_pull_is_written_where_the_lock_s_state_holds_another_file_that_no_longer_reads() {
    for (args, _) in WRITTEN {
        let run = at_a_second(Some(PUBLISHED), |files| {
            files.insert(format!("spec/{LINT}"), PUBLISHED.to_owned());
            // No version reads a comment: it stands for a text that an older one read.
            let product = files.get_mut(&format!("spec/{PRODUCT}")).unwrap();
            product.push_str("# read once\n");
        });
        let output = pull(&run.scratch, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(!run.scratch.file(LINT).exists(), "{args:?}");
    }
}

#[test]
fn a_pull_over_a_tree_without_a_lint_configuration_asks_the_remote_for_nothing_more() {
    for (args, asked) in WRITTEN {
        let run = at_an_unpinned(Some(PUBLISHED), None);
        let output = pull(&run.scratch, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert_eq!(calls(&run), ["/head", asked]);
    }
}

#[test]
fn a_pull_over_an_unpinned_lint_configuration_is_refused_where_the_remote_lacks_the_lock_s_state() {
    let mut run = at_an_unpinned(Some(PUBLISHED), Some(PUBLISHED));
    let key = run.history.key.clone();
    let lock = run.lock();
    let root = lock["stateRoot"].as_str().unwrap();
    // The remote holds the first state alone, or a second one of another root with the same file.
    let first = run.history.states[0].clone();
    let other = adding(PUBLISHED, &first);
    for held in [vec![first.clone()], vec![first, other]] {
        run = run.serving(RemoteScenario::accepting(&key).holding("Reading List", held));
        let before = tree(&run.scratch.0);
        let output = pull(&run.scratch, &["--sequence", "1"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let message = Connected::message(&output);
        assert!(message.starts_with("cannot tell whether"), "{message}");
        for named in ["spec/lint.yaml", "publish sequence 2", root] {
            assert!(message.contains(named), "{message}");
        }
        assert_eq!(tree(&run.scratch.0), before);
        assert_eq!(run.lock(), lock);
    }
    // The way on that the refusal names.
    fs::remove_file(run.scratch.file(LINT)).unwrap();
    let output = pull(&run.scratch, &["--sequence", "1"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn a_lock_s_state_that_does_not_read_is_refused_naming_the_remote_s_address_and_the_cause() {
    let run = at_an_unpinned(Some(PUBLISHED), Some(PUBLISHED));
    let lock = run.lock();
    let head = json!({ "publishSequence": 2, "stateRoot": lock["stateRoot"] });
    let before = tree(&run.scratch.0);
    let outside = json!([{ "path": "notes/\u{1b}[0mlint.yaml", "text": PUBLISHED }]);
    for (files, cause) in [
        (json!(null), "gave no files"),
        (
            json!([{ "path": "spec/lint.yaml" }]),
            "gave a file without its path or text",
        ),
        (
            outside,
            "gave a file outside spec/: notes/\\u{1b}[0mlint.yaml",
        ),
    ] {
        // One answer stands for the head and for the state.
        let answer = json!({ "head": head, "lock": lock, "files": files });
        let server = Server::start(Always(Response::json(200, &answer)));
        let address = document_address(&server.url(), &run.history.key);
        let (mut command, _) = signed_in::command(&run.scratch, BrowserScenario::Absent, None);
        let output = command
            .args(["pull", "--sequence", "1", "--format", "json"])
            .env("LOFT_REMOTE_ENDPOINT", &address)
            .env("LOFT_REMOTE_TOKEN", TOKEN)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let message = Connected::message(&output);
        let said =
            format!("{address}: the remote's published state does not read: the remote {cause}");
        assert!(message.contains(&said), "{message}");
        assert_eq!(tree(&run.scratch.0), before);
    }
}

#[test]
fn a_pull_over_a_lint_configuration_the_lock_pins_asks_the_remote_for_nothing_more() {
    let run = connected(1, 1, RemoteScenario::accepting);
    let first = run.history.states[0].clone();
    let second = adding(PUBLISHED, &first);
    assert_eq!(second.lock["stateView"], 2);
    place(&run.scratch, &second);
    let key = run.history.key.clone();
    let run = run.serving(
        RemoteScenario::accepting(&key).holding("Reading List", vec![first.clone(), second]),
    );
    fs::write(run.scratch.file(LINT), CHANGED).unwrap();
    refused_over_the_change(&run, "the tree");
    assert!(calls(&run).is_empty(), "the lock alone says so");
    fs::write(run.scratch.file(LINT), PUBLISHED).unwrap();
    let output = pull(&run.scratch, &["--sequence", "1"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(calls(&run), ["/head", "/states/1"]);
    assert_eq!(written_lock(&run.scratch), first.lock);
}

#[test]
fn a_lint_configuration_the_head_and_the_tree_both_added_one_of_them_empty_is_the_other_one() {
    for (ours, theirs) in [("", PUBLISHED), (PUBLISHED, "")] {
        let run = connected(2, 2, RemoteScenario::accepting);
        let mut states = run.history.states.clone();
        states.push(adding(theirs, &states[1]));
        let key = run.history.key.clone();
        let run = run.serving(RemoteScenario::accepting(&key).holding("Reading List", states));
        fs::write(run.scratch.file(LINT), ours).unwrap();
        let output = pull(&run.scratch, &[]);
        assert_eq!(output.status.code(), Some(0), "{ours:?}: {output:?}");
        let merged = fs::read_to_string(run.scratch.file(LINT)).unwrap();
        assert_eq!(merged, PUBLISHED, "{ours:?}, {theirs:?}");
    }
}
