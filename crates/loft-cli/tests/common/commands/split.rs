//! The sub-assembly a command of the registry runs over: the first sub-assembly of a main
//! Assembly at Build, whose approved spec diff changes a criterion of Add a book for it and one of
//! Share a list for the second, started at Specify in a worktree of its own, which holds the
//! Reading List as its base does. The main's worktree lies at [`MAIN_TREE`] in the sub-assembly's,
//! so that both go with the scratch directory. Both are built once for each build of `loft`, in
//! the fixture cache, and copied into each scratch directory: the main takes a dozen commands.

use std::path::{Path, PathBuf};

use loftspec::codec;
use plant_fixture_cache::{Inputs, cached};
use serde_json::{Value, json};
use software_plant::GitScenario;
use software_plant::git::{Changed, Made};

use crate::common::base::COMMIT;
use crate::common::snapshot::copy_tree;
use crate::common::yard::{HEAD, Yard, document, on_head};
use crate::common::{Scratch, reading_list, tree, workspace};

/// The main's branch, and the sub-assembly's.
const MAIN: &str = "feature";
const SUB: &str = "feat/keep-a-shelf";

/// Where the main's worktree lies in the sub-assembly's.
const MAIN_TREE: &str = ".main";

/// The commit the sub-assembly's HEAD names, and the one of the main's branch that holds the
/// state its spec diff was approved at.
const SUB_HEAD: &str = "5ab05ab05ab05ab05ab05ab05ab05ab05ab05ab0";
const PINNED: &str = "9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e";

/// The Features the main's answer names, the first for Keep a shelf and the second for Share it,
/// and the criterion of each that its spec diff changes.
const ADD_A_BOOK: &str = "00000000-0000-4000-8000-00000000001e";
const SHARE_A_LIST: &str = "00000000-0000-4000-8000-000000000020";
const ADDED: &str = "00000000-0000-4000-8000-000000000029";
const SERVED: &str = "00000000-0000-4000-8000-000000000036";

/// Copies the sub-assembly's worktree into `scratch`, and the main's into its [`MAIN_TREE`].
pub fn sub_assembly(scratch: &Scratch) {
    let built = built();
    copy_tree(&built.join("sub"), &scratch.0);
    copy_tree(&built.join("main"), &scratch.0.join(MAIN_TREE));
}

/// git as the sub-assembly's worktree at `root` sees it, beside the main's at its [`MAIN_TREE`].
pub fn git(root: &Path) -> GitScenario {
    seen((&root.join(MAIN_TREE), root))
}

/// The entry of the fixture cache that holds the main's worktree under `main` and the
/// sub-assembly's under `sub`.
fn built() -> PathBuf {
    let inputs = Inputs::default()
        .file(Path::new(env!("CARGO_BIN_EXE_loft")))
        .file(&workspace().join("testdata/v1/reading-list/loft-authored-state.json"))
        .bytes("builder", include_bytes!("split.rs"));
    cached("sub-assembly", &inputs, |out| {
        let main = main_planned();
        let sub = Scratch::with_reading_list();
        let tree = sub.0.canonicalize().unwrap().display().to_string();
        let parent = format!("{MAIN}:shelf");
        let args = [
            "yard",
            "assembly",
            "start",
            "--session",
            "s1",
            "--parent",
            &parent,
        ];
        let output = (main
            .scratch
            .command(Some(&seen((&main.scratch.0, &sub.0))), &main.clock))
        .args(args)
        .args(["--tree", &tree, "--format", "json"])
        .output()
        .unwrap();
        let started = document("assembly-start", &output);
        assert_eq!(output.status.code(), Some(0), "{started}");
        copy_tree(&main.scratch.0, &out.join("main"));
        copy_tree(&sub.0, &out.join("sub"));
    })
}

/// A main Assembly in a tree that holds the Reading List, at Build with its plan approved: its
/// intent split in two, Keep a shelf and Share it, and its spec diff, which changes [`ADDED`] for
/// the first and [`SERVED`] for the second, each approved by the person.
fn main_planned() -> Yard {
    let yard = Yard::with_spec();
    let output = yard.run(&["assembly", "start", "--session", "s1"]);
    let started = document("assembly-start", &output);
    assert_eq!(output.status.code(), Some(0), "{started}");
    let aims = json!([{"aim": "A reader keeps a shelf.", "because": "Readers lose books."},
                      {"aim": "A reader shares it.", "because": "Friends ask."}]);
    let split = json!([{"name": "Keep a shelf", "aims": [1], "size": "M",
                        "hiddenBy": "The command is not listed."},
                       {"name": "Share it", "aims": [2], "size": "S",
                        "hiddenBy": "The link is refused."}]);
    let size = json!({"size": "L", "source": "reach",
                      "reach": {"features": 6, "requirements": 20, "criteria": 40, "parts": 3,
                                "tasks": 12}});
    let intent = json!({"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
                        "markdown": "Books lie on the floor.", "gate": "intent-agreed",
                        "aims": aims, "size": size, "split": split});
    approved(&yard, &json!([intent]), "intent");
    moved(&yard, "order", "specify");
    yard.scratch.edit(
        "products/reading-list/shelf/add-a-book.yaml",
        "appears on the shelf.",
        "appears on the shelf at once.",
    );
    yard.scratch.edit(
        "products/reading-list/sharing/share-a-list.yaml",
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
    let answers = json!([{"to": 1, "metBy": [ADD_A_BOOK]}, {"to": 2, "metBy": [SHARE_A_LIST]}]);
    let spec = json!([{"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"},
                      {"id": "spec", "kind": "approval", "stage": "specify", "title": "spec",
                       "gate": "spec-approved", "answers": answers}]);
    approved(&yard, &spec, "spec");
    moved(&yard, "specify", "build");
    let task = |id: &str, number: Option<u32>, serves: &str| {
        let mut task = json!({"id": id, "kind": "task", "stage": "build", "title": id,
                              "state": "open", "serves": [serves]});
        if let Some(number) = number {
            task["subAssembly"] = json!(number);
        }
        task
    };
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
                       "markdown": "Agreed.", "gate": "plan-approved"},
                      task("shelf", Some(1), ADDED), task("share", Some(2), SERVED),
                      task("launch", None, ADD_A_BOOK)]);
    approved(&yard, &plan, "plan");
    yard
}

/// Sends `batch` as session `s1`'s main agent, and records the person's approval of its block
/// `block`.
fn approved(yard: &Yard, batch: &Value, block: &str) {
    let sent = yard.write("s1", &batch.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let answers = json!([{"block": block, "verdict": "approved"}]).to_string();
    let answered = yard.answer("s1", &answers);
    assert_eq!(answered["outcome"], "answered", "{answered}");
}

/// Finishes the stage `from` and makes `to` active.
fn moved(yard: &Yard, from: &str, to: &str) {
    let batch = json!([{"id": from, "kind": "stage", "title": from, "status": "done"},
                       {"id": to, "kind": "stage", "title": to, "status": "active"}]);
    let written = yard.write("s1", &batch.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// git as the sub-assembly's worktree `sub` sees it beside the main's `main`: its HEAD is
/// [`SUB_HEAD`], its base `develop`, which tracks no remote, holds the Reading List, and the
/// main's branch holds since that base only [`PINNED`], whose `spec/` is the main's as it now is.
fn seen((main, sub): (&Path, &Path)) -> GitScenario {
    let path = |tree: &Path| tree.canonicalize().unwrap().display().to_string();
    let pinned = Made {
        commit: PINNED.to_owned(),
        author: "Plant".to_owned(),
        email: "plant@example.com".to_owned(),
        at: 1_700_000_000,
        subject: "Commit the specification".to_owned(),
        changed: vec![Changed {
            path: "spec/loftspec.yaml".to_owned(),
            added: Some(1),
            removed: Some(0),
        }],
    };
    let git = (on_head(SUB).cut_from("feat/other"))
        .with_worktree(&path(main), HEAD, Some(MAIN))
        .with_worktree(&path(sub), HEAD, Some(SUB))
        .base("HEAD", SUB_HEAD)
        .base("develop", COMMIT)
        .base("refs/heads/develop", COMMIT)
        .base("pinned", PINNED)
        .logging(&format!("{COMMIT}..HEAD"), &[pinned]);
    let git = holding(git, ("develop", &reading_list()), 0x1000);
    holding(git, ("pinned", &tree(main)), 0x2000)
}

/// `git` whose commit for `revision` holds each of `files` under `spec/`, each stored as an object
/// of its own, numbered from `first`.
fn holding(
    mut git: GitScenario,
    (revision, files): (&str, &codec::Files),
    first: usize,
) -> GitScenario {
    for (number, (path, bytes)) in files.iter().enumerate() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let object = format!("{:040x}", first + number);
        git = git.file_at(revision, &path.to_string(), &object, &text);
    }
    git
}
