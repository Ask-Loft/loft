//! The parts of a main Assembly's spec diff through the commands: a read gives each part of the
//! approved spec diff by the keys of its nodes, and each task by the sub-assembly that works it;
//! the approval of the spec diff, a task of Build and the plan are refused where the split asks
//! more of them, each refusal changing no file; and the main's brief at Build counts each
//! sub-assembly's part and lists the nodes of the main's own part alone.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::flag::REMOVE_A_BOOK_FILE;
use super::{SHARE, STORE_A_SHELF, STORE_A_SHELF_KEY};
use crate::common::served::{Served, log_of};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::station_briefs::text_at;
use crate::yard::assembly::{SERVED, approve, assembly, moving, planned, sized, started_with};

/// The Features of the Reading List the answer names: Add a book under the first aim, and Share a
/// list under the second.
pub(super) const ADD_A_BOOK: &str = "00000000-0000-4000-8000-00000000001e";
pub(super) const SHARE_A_LIST: &str = "00000000-0000-4000-8000-000000000020";
/// The criterion of Add a book that the spec diff changes; [`SERVED`] is the one of Share a list.
pub(super) const ADDED: &str = "00000000-0000-4000-8000-000000000029";
pub(super) const ADD_A_BOOK_FILE: &str = "products/reading-list/shelf/add-a-book.yaml";

/// The intent of two aims, split into Keep a shelf, which meets the first, and Share it, which
/// meets the second.
fn intent() -> Value {
    let aims = json!([{"aim": "A reader keeps a shelf.", "because": "Readers lose books."},
                      {"aim": "A reader shares it.", "because": "Friends ask."}]);
    let split = json!([{"name": "Keep a shelf", "aims": [1], "size": "M",
                        "hiddenBy": "The command is not listed."},
                       {"name": "Share it", "aims": [2], "size": "S",
                        "hiddenBy": "The link is refused."}]);
    json!({"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
           "markdown": "Books lie on the floor.", "gate": "intent-agreed", "aims": aims,
           "size": sized(), "split": split})
}

/// A main Assembly started in a tree that holds the Reading List, whose intent, split in two, the
/// person agreed, its agent at Specify.
pub(super) fn main_specifying() -> Yard {
    main_specifying_with(&json!([]))
}

/// [`main_specifying`] whose split's second sub-assembly, Share it, waits on the sub-assemblies
/// `waits`.
pub(super) fn main_specifying_with(waits: &Value) -> Yard {
    let yard = started_with(Yard::with_spec());
    let mut intent = intent();
    if waits.as_array().is_some_and(|waits| !waits.is_empty()) {
        intent["split"][1]["waitsOn"] = waits.clone();
    }
    let sent = yard.write("s1", &json!([intent]).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "intent");
    let moved = yard.write("s1", &moving("order", "specify"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// Changes the criterion of Add a book and, where `share` says, the one of Share a list.
fn changed(yard: &Yard, share: bool) {
    yard.scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf.",
        "appears on the shelf at once.",
    );
    if share {
        yard.scratch.edit(
            SHARE,
            "An edit made through the link is refused.",
            "An edit made through the link is refused, and the link says so.",
        );
    }
}

/// The batch that records the view `view` of the spec diff and sends after it its approval `spec`,
/// which names Add a book under the first aim and Share a list under the second.
pub(super) fn spec_diff(view: &str) -> String {
    json!([{"id": view, "kind": "loft", "stage": "specify", "view": "spec-change"},
           {"id": "spec", "kind": "approval", "stage": "specify", "title": "spec",
            "gate": "spec-approved",
            "answers": [{"to": 1, "metBy": [ADD_A_BOOK]}, {"to": 2, "metBy": [SHARE_A_LIST]}]}])
    .to_string()
}

/// [`main_specifying`], whose spec diff, which changes a criterion of each part, the person
/// approved, its agent at Build.
pub(super) fn main_building() -> Yard {
    building(main_specifying())
}

/// The main `yard` at Specify, whose spec diff, which changes a criterion of each part, the person
/// approved, its agent at Build.
pub(super) fn building(yard: Yard) -> Yard {
    changed(&yard, true);
    let sent = yard.write("s1", &spec_diff("view"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// The open task `id` of Build that serves `serves`, worked by the sub-assembly `number` where
/// one is given.
pub(super) fn task(id: &str, number: Option<u32>, serves: &[&str]) -> Value {
    let mut task = json!({"id": id, "kind": "task", "stage": "build", "title": id,
                          "state": "open", "serves": serves});
    if let Some(number) = number {
        task["subAssembly"] = json!(number);
    }
    task
}

/// The plan of Build, with `tasks`.
pub(super) fn plan(tasks: &[Value]) -> Value {
    let mut batch = vec![
        json!({"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
                                "markdown": "Agreed.", "gate": "plan-approved"}),
    ];
    batch.extend_from_slice(tasks);
    Value::Array(batch)
}

/// The messages that refuse `batch` written to `yard` with `extra` arguments, no file of which
/// changes.
fn refused(yard: &Yard, batch: &Value, extra: &[&str]) -> Vec<String> {
    let before = snapshot(&yard.scratch.0);
    let mut args = vec!["write", "--session", "s1"];
    args.extend_from_slice(extra);
    let output = yard.run_with(&args, &batch.to_string());
    assert_eq!(output.status.code(), Some(1), "{batch}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let refused = document("write", &output);
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

fn says(found: &[String], words: &[&str]) {
    assert!(
        found
            .iter()
            .any(|message| words.iter().all(|word| message.contains(word))),
        "{words:?}: {found:?}"
    );
}

#[test]
fn a_read_of_a_main_assembly_gives_each_part_of_its_approved_spec_diff_by_the_keys_of_its_nodes() {
    let yard = main_specifying();
    changed(&yard, true);
    let sent = yard.write("s1", &spec_diff("view"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let waiting = assembly(&yard);
    assert_eq!(waiting.get("parts"), None, "{waiting}");
    approve(&yard, "spec");
    let parts = json!([
        {"subAssembly": 1, "name": "Keep a shelf", "nodes": [{"key": ADDED, "change": "changed"}]},
        {"subAssembly": 2, "name": "Share it", "nodes": [{"key": SERVED, "change": "changed"}]},
        {"main": true, "nodes": []},
    ]);
    let read = yard.read("s1", &[]);
    assert_eq!(read["yardLog"]["assembly"]["parts"], parts);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let page = log_of(&yard, &served, read["branch"].as_str().unwrap());
    assert_eq!(page["yardLog"]["assembly"]["parts"], parts);
    let unsplit = planned(Yard::with_spec());
    let given = assembly(&unsplit);
    assert_eq!(given.get("parts"), None, "{given}");
}

#[test]
fn an_approval_that_leaves_a_sub_assembly_no_criterion_to_measure_is_refused_naming_it() {
    let yard = main_specifying();
    changed(&yard, false);
    let batch: Value = serde_json::from_str(&spec_diff("view")).unwrap();
    let found = refused(&yard, &batch, &["--send"]);
    assert_eq!(found.len(), 1, "{found:?}");
    says(
        &found,
        &[
            "block `spec`, field `answers`",
            "the sub-assembly 2 (\"Share it\") holds in its part no criterion",
            "a sub-assembly delivers a part its own tests can measure",
        ],
    );
}

#[test]
fn a_task_naming_no_sub_assembly_of_the_split_or_one_named_already_or_leaving_its_part_is_refused()
{
    let yard = main_building();
    let found = refused(&yard, &json!([task("lamp", Some(3), &[ADDED])]), &[]);
    says(
        &found,
        &[
            "block `lamp`, field `subAssembly`",
            "names the sub-assembly 3",
        ],
    );
    let first = yard.write(
        "s1",
        &json!([task("shelf", Some(1), &[ADDED])]).to_string(),
        &[],
    );
    assert_eq!(first["outcome"], "written", "{first}");
    let found = refused(&yard, &json!([task("again", Some(1), &[ADDED])]), &[]);
    says(
        &found,
        &[
            "block `again`, field `subAssembly`",
            "the task `shelf` names already",
        ],
    );
    let found = refused(&yard, &json!([task("share", Some(2), &[ADDED])]), &[]);
    says(
        &found,
        &[
            "block `share`, field `serves`",
            &format!("criterion `{SERVED}` \"An edit made through the link is refused, and"),
        ],
    );
}

#[test]
fn a_sub_assembly_written_to_a_task_of_an_assembly_with_no_split_is_refused() {
    let yard = planned(Yard::with_spec());
    let found = refused(&yard, &json!([task("lamp", Some(1), &[SERVED])]), &[]);
    says(
        &found,
        &["field `subAssembly`", "no agreed intent holds a split"],
    );
}

/// The file of `folder`, at any depth, that holds `text`.
fn holding(folder: &Path, text: &str) -> Option<std::path::PathBuf> {
    fs::read_dir(folder).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return holding(&path, text);
        }
        (fs::read_to_string(&path).ok()?.contains(text)).then_some(path)
    })
}

#[test]
fn a_plan_is_refused_until_its_tasks_name_every_sub_assembly_and_a_read_gives_each_task_s() {
    let yard = main_building();
    let found = refused(
        &yard,
        &plan(&[task("shelf", Some(1), &[ADDED])]),
        &["--send"],
    );
    says(
        &found,
        &[
            "block `plan`, field `gate`",
            "the sub-assembly 2 (\"Share it\") has no task of `build` that names it",
        ],
    );
    let tasks = [
        task("shelf", Some(1), &[ADDED]),
        task("share", Some(2), &[SERVED]),
        task("launch", None, &[ADD_A_BOOK]),
    ];
    let sent = yard.write("s1", &plan(&tasks).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let read = yard.read("s1", &[]);
    let body = |id: &str| block(&read, id)["version"]["body"].clone();
    assert_eq!(body("shelf")["subAssembly"], 1);
    assert_eq!(body("share")["subAssembly"], 2);
    let launch = body("launch");
    assert_eq!(launch.get("subAssembly"), None, "{launch}");
    assert_eq!(launch.get("subAssemblyKey"), None, "{launch}");

    // Once a sub-assembly has started, Yard Client records its Yard Log's key and its branch.
    let branch = read["branch"].as_str().unwrap();
    let file = holding(&yard.folder(branch), "subAssembly: 2").unwrap();
    let text = fs::read_to_string(&file).unwrap();
    let line = text
        .lines()
        .find(|line| line.contains("subAssembly: 2"))
        .unwrap();
    let indent = &line[..line.len() - line.trim_start().len()];
    let key = "01a29923-4181-7464-a0ee-fb2f26e81500";
    let started = format!(
        "{line}\n{indent}subAssemblyKey: {key}\n{indent}subAssemblyBranch: \"feat/share-it\""
    );
    fs::write(&file, text.replacen(line, &started, 1)).unwrap();
    let read = yard.read("s1", &[]);
    let share = &block(&read, "share")["version"]["body"];
    assert_eq!(share["subAssembly"], 2, "{share}");
    assert_eq!(share["subAssemblyKey"], key, "{share}");
    assert_eq!(share["subAssemblyBranch"], "feat/share-it", "{share}");
}

/// The proposed decision Index books by author, which the answer names under the first aim.
const BY_AUTHOR: &str = "decisions/index-books-by-author.yaml";
const BY_AUTHOR_KEY: &str = "00000000-0000-4000-8000-000000000078";
/// The criterion of Remove a book that no aim names.
const ABSENT: &str = "00000000-0000-4000-8000-00000000002f";
const ABSENT_NAME: &str = "Removing an absent book reports the book as absent, by its title.";

/// [`main_specifying`], whose spec diff gives Keep a shelf a criterion of Add a book and the
/// decision Index books by author changed, Share it a criterion of Share a list changed, and the
/// main [`ABSENT`] and the decision Store a shelf in one file changed, which the agent's decision
/// bears on, approved; its agent at Build.
fn main_owning() -> Yard {
    let yard = main_specifying();
    changed(&yard, true);
    let scratch = &yard.scratch;
    scratch.edit(BY_AUTHOR, "by author.\"", "by author, then by title.\"");
    scratch.edit(STORE_A_SHELF, "read whole.\"", "always read whole.\"");
    scratch.edit(
        REMOVE_A_BOOK_FILE,
        "reports the book as absent and changes nothing.",
        "reports the book as absent, by its title.",
    );
    let owning = json!({"id": "owning", "kind": "decision", "stage": "specify",
                        "title": "The main keeps the rest", "consequence": "Readers see it whole.",
                        "takenBy": "agent", "bearsOn": [ABSENT, STORE_A_SHELF_KEY]});
    let mut batch: Vec<Value> = serde_json::from_str(&spec_diff("view")).unwrap();
    batch[1]["answers"][0]["metBy"] = json!([ADD_A_BOOK, BY_AUTHOR_KEY]);
    batch.insert(0, owning);
    let sent = yard.write("s1", &Value::Array(batch).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

#[test]
fn a_main_s_build_brief_says_to_ask_the_person_to_start_a_sub_assembly_that_waits_on_a_merge() {
    let text = text_at(&main_building(), "build");
    for said in [
        "A sub-assembly's merge starts no turn of yours.",
        "While a sub-assembly waits on another's merge and none is left that you can start, ask \
         the person to start it, in a `question` of the `build` stage with the options \
         `Start <name>` and `Hold`, and wait on it.",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
}

#[test]
fn a_main_s_build_brief_counts_each_sub_assembly_s_part_and_lists_the_main_s_own_nodes_alone() {
    let yard = main_owning();
    let text = text_at(&yard, "build");
    let pin = &assembly(&yard)["pins"][0];
    assert!(text.contains(pin["stateRoot"].as_str().unwrap()), "{text}");
    if let Some(commit) = pin["commit"].as_str() {
        assert!(text.contains(commit), "{text}");
    }
    let none = "0 nodes and 0 decisions";
    let row = |sub: &str, changes: &str| format!("| {sub} | {none} | {changes} | {none} |");
    let counted = [
        row("1, Keep a shelf", "1 node and 1 decision"),
        row("2, Share it", "1 node and 0 decisions"),
    ];
    for line in counted {
        assert!(text.lines().any(|at| at == line), "no row {line}: {text}");
    }
    let line = |key: &str| {
        (text.lines().find(|line| line.contains(key)))
            .unwrap_or_else(|| panic!("no line names {key}: {text}"))
    };
    assert_eq!(
        line(ABSENT),
        format!("- changed criterion AC-4 `{ABSENT}`: {ABSENT_NAME}")
    );
    assert_eq!(
        line(STORE_A_SHELF_KEY),
        format!("- changed decision ADR-1 `{STORE_A_SHELF_KEY}`: Store a shelf in one file")
    );
    for parted in [ADDED, SERVED, BY_AUTHOR_KEY] {
        assert!(!text.contains(parted), "{parted}: {text}");
    }
    assert!(
        text.contains("A read of the main gives each part by the keys of its nodes"),
        "{text}"
    );
}
