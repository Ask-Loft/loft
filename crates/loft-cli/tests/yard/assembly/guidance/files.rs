//! What the briefs of Build and QA say where the spec diff the person approved adds, changes or
//! removes a file beside the document, `spec/lint.yaml` or `spec/berth.yaml`: each such file, with
//! how to read its change, and, where nothing else changed, that no node did, with what the person
//! approved.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::specify::SHARE;
use super::super::station_briefs::text_at;
use super::super::{SERVED, answering, approve, gated, moving, specified, specifying};
use crate::common::base::{COMMIT, COMPANIONS};
use crate::common::tree;
use crate::common::yard::{Yard, block, files};

/// The commit another base revision gives.
const OTHER: &str = "0ddba11c0ddba11c0ddba11c0ddba11c0ddba11c";

/// What a brief says of a file at `path` that the spec diff changes or removes, as `change` says.
fn read_in_git(change: &str, path: &str) -> String {
    format!("- {change} file `{path}`: `git diff {COMMIT} -- {path}` shows its change")
}

/// What a brief says of the declaration where the spec diff adds it.
const READ_WHOLE: &str = "- added file `spec/berth.yaml`: read the whole file";

/// The brief at Build of the Assembly in `yard`, whose agent is at Specify, once the person
/// approved the spec diff that `batch` records and sends as `spec`.
fn at_build(yard: &Yard, batch: &str) -> String {
    let sent = yard.write("s1", batch, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    text_at(yard, "build")
}

/// The brief [`at_build`] gives, and the brief at QA once the person approved the plan too.
fn briefs(yard: &Yard, batch: &str) -> [String; 2] {
    let build = at_build(yard, batch);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(yard, "plan");
    yard.write("s1", &moving("build", "qa"), &[]);
    [build, text_at(yard, "qa")]
}

/// An Assembly at Specify whose tree differs from its base in the files alone.
fn changing_the_files() -> Yard {
    let yard = specifying(files::with_a_lint_configuration());
    files::change(&yard);
    yard
}

/// An Assembly at Specify whose base holds both files, and whose tree changes `spec/lint.yaml` and
/// holds `spec/berth.yaml` no more.
fn changing_one_and_removing_the_other() -> Yard {
    let mut yard = files::with_a_lint_configuration();
    files::change(&yard);
    yard.rebased();
    let yard = specifying(yard);
    let [(lint, text, _), (monitoring, _, _)] = COMPANIONS;
    fs::write(yard.scratch.file(lint), text).unwrap();
    fs::remove_file(yard.scratch.file(monitoring)).unwrap();
    yard
}

/// The repository of `yard` with one more base revision, `main`, whose commit is [`OTHER`] and
/// holds the tree as it now is.
fn with_another_base(yard: &Yard) -> GitScenario {
    let held = tree(&yard.scratch.0);
    let main = yard.git.clone().base("main", OTHER);
    (held.iter().enumerate()).fold(main, |git, (number, (path, bytes))| {
        let object = format!("{:040x}", held.len() + number);
        let text = String::from_utf8(bytes.clone()).unwrap();
        git.file_at("main", &path.to_string(), &object, &text)
    })
}

/// Asserts that `brief` holds each of `lines`.
fn holds(brief: &str, lines: &[&str]) {
    for line in lines {
        assert!(brief.lines().any(|each| each == *line), "{line}: {brief}");
    }
}

/// Asserts that `brief` gives each file that [`files::change`] leaves apart from the base on a line
/// of its own, with how to read its change.
fn gives_each_file(brief: &str) {
    holds(
        brief,
        &[&read_in_git("changed", "spec/lint.yaml"), READ_WHOLE],
    );
}

#[test]
fn at_build_the_brief_gives_each_changed_file_by_its_path_and_how_it_changed() {
    let build = at_build(&changing_the_files(), &specified("view", "spec"));
    gives_each_file(&build);
}

#[test]
fn at_qa_the_brief_gives_each_changed_file_by_its_path_and_how_it_changed() {
    let [_, qa] = briefs(&changing_the_files(), &specified("view", "spec"));
    gives_each_file(&qa);
}

#[test]
fn for_a_file_the_spec_diff_changes_or_removes_the_briefs_give_the_git_diff_since_the_base_commit()
{
    let changed = read_in_git("changed", "spec/lint.yaml");
    let removed = read_in_git("removed", "spec/berth.yaml");
    for brief in briefs(
        &changing_one_and_removing_the_other(),
        &specified("view", "spec"),
    ) {
        holds(&brief, &[&changed, &removed]);
    }
}

#[test]
fn the_briefs_say_to_run_the_git_diff_they_give_in_the_directory_that_holds_the_specification() {
    let sentence = "Run `git diff` in the directory of the Assembly's worktree that holds \
                    `spec/`: elsewhere it prints nothing, and does not fail.";
    for brief in briefs(&changing_the_files(), &specified("view", "spec")) {
        holds(&brief, &[sentence]);
    }
    let added = specifying(Yard::with_spec());
    files::declare(&added);
    for brief in briefs(&added, &specified("view", "spec")) {
        holds(&brief, &[READ_WHOLE]);
        assert!(!brief.contains("git diff"), "{brief}");
    }
}

#[test]
fn the_git_diff_of_a_brief_starts_at_the_base_of_the_approved_view_and_not_of_one_recorded_later() {
    let mut yard = changing_the_files();
    at_build(&yard, &specified("view", "spec"));
    yard.git = with_another_base(&yard);
    let later = json!([{"id": "later", "kind": "loft", "stage": "build", "view": "spec-change",
                        "base": "main"}]);
    yard.write("s1", &later.to_string(), &[]);
    let read = yard.read("s1", &["--reports"]);
    let report = &block(&read, "later")["version"]["body"]["report"];
    assert_eq!(report["status"]["base"]["commit"], OTHER, "{report}");
    gives_each_file(&text_at(&yard, "build"));
}

#[test]
fn for_a_file_the_spec_diff_adds_the_briefs_say_to_read_the_whole_file_and_give_no_git_diff() {
    for brief in briefs(&changing_the_files(), &specified("view", "spec")) {
        holds(&brief, &[READ_WHOLE]);
        assert!(!brief.contains("-- spec/berth.yaml"), "{brief}");
    }
}

#[test]
fn a_spec_diff_of_files_and_nodes_gives_both_in_the_briefs_and_no_approval_text() {
    let yard = changing_the_files();
    yard.scratch.edit(SHARE, "link is refused.", "link fails.");
    for brief in briefs(&yard, &specified("view", "spec")) {
        gives_each_file(&brief);
        let node = format!("`{SERVED}`: An edit made through the link fails.");
        assert!(brief.contains(&node), "{brief}");
        assert!(!brief.contains("It changes no"), "{brief}");
        assert!(!brief.contains("### spec"), "{brief}");
    }
}

#[test]
fn where_only_a_file_changed_the_briefs_say_that_no_node_changes_and_not_that_nothing_does() {
    for brief in briefs(&changing_the_files(), &specified("view", "spec")) {
        let sentence = "It changes no node: the work builds on the specification as this change \
                        leaves it";
        assert!(brief.contains(sentence), "{brief}");
        assert!(!brief.contains("It changes nothing"), "{brief}");
        assert!(!brief.contains("as it stands"), "{brief}");
    }
}

/// The batch that records the view of the change at Specify and `approval` after it.
fn viewed(approval: &Value) -> String {
    json!([{"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"}, approval])
        .to_string()
}

#[test]
fn where_only_a_file_changed_the_briefs_give_the_answer_the_person_approved() {
    let mut answer = answering("spec");
    let held = "The declaration names the shelf's events.";
    answer["answers"] = json!([{"to": 1, "metBy": [SERVED], "because": held}]);
    for brief in briefs(&changing_the_files(), &viewed(&answer)) {
        assert!(brief.contains("### spec\n\n1. A reader keeps a shelf."));
        let met = brief.lines().find(|line| line.contains(SERVED));
        assert!(
            met.is_some_and(|line| line.contains("criterion AC-")),
            "{brief}"
        );
        assert!(brief.contains(held), "{brief}");
    }
}

/// Leaves the intent the person agreed with its words alone, as an earlier `loft` recorded it.
fn without_aims(yard: &Yard) {
    let order = block(&yard.read("s1", &[]), "order")["key"].clone();
    let name = format!("{}.yaml", order.as_str().unwrap());
    let file = yard.folder("feature").join(name);
    let text = fs::read_to_string(&file).unwrap();
    let from = text.find("        aims:\n").expect("the intent holds aims");
    let to = from + text[from..].find("    responses:\n").unwrap();
    fs::write(file, format!("{}{}", &text[..from], &text[to..])).unwrap();
}

#[test]
fn where_only_a_file_changed_the_briefs_give_the_words_of_an_approval_with_no_answer() {
    let yard = changing_the_files();
    without_aims(&yard);
    let words = json!({"id": "spec", "kind": "approval", "stage": "specify", "title": "Watched",
                       "gate": "spec-approved", "markdown": "It declares the shelf's events."});
    for brief in briefs(&yard, &viewed(&words)) {
        gives_each_file(&brief);
        assert!(
            brief.contains("### Watched\n\nIt declares the shelf's events."),
            "{brief}"
        );
        assert!(!brief.contains("It changes nothing"), "{brief}");
    }
}
