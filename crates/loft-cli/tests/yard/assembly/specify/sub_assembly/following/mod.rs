//! A split feature following its base (the Feature "Follow the base"), with git as the simulator
//! scripts it: a read of an Assembly gives where its branch stands against its base as git last
//! fetched it, and what the move touches; a read of a main, or of a sub-assembly of it at work,
//! gives each recorded merge of a sub-assembly of that main that moved the base; the person is
//! asked of a move with a base-move question, whose answer may send the Assembly back; a move
//! or a rebase that waits on their answer holds the Assembly's gates and tasks; and the guards
//! hold a rebase or a merge of the base mid-task, between two tasks where its move changes what was
//! agreed or cannot be measured, and where the person did not choose it.

mod agreed;
mod answers;
mod behind;
mod carried;
mod guards;
mod holds;
mod merges;
mod questions;
mod rebase;
mod remote_base;
mod touched;
mod unmeasured;

use serde_json::{Value, json};
use software_plant::GitScenario;
use software_plant::git::{Changed, Made};

use super::{ADDED, PINNED, holding, task};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{CHECK, SERVED, planned, work};

/// Where the branch left `origin/develop`, as git last fetched it.
pub const MERGE_BASE: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
/// The branch's own commit since the merge base, which changes `src/shelf.rs`.
pub const OWN: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
/// The commits `origin/develop` holds since the merge base, the second its tip.
pub const MOVED: &str = "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";
pub const TIP: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
/// The commit the main's HEAD names as it reads, apart from the one it pinned its spec diff at.
pub const NOW: &str = "d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0";
/// The remote-tracking branch the local `develop` tracks.
pub const FETCHED: &str = "refs/remotes/origin/develop";

/// The criterion of Add a book that no spec diff touches, beneath the Feature the answer names.
pub const IN_ORDER: &str = "00000000-0000-4000-8000-00000000002c";
/// The criterion of Remove a book, which neither the spec diff nor the answer names.
pub const ABSENT: &str = "00000000-0000-4000-8000-00000000002f";
pub const ABSENT_FILE: &str = "products/reading-list/shelf/remove-a-book.yaml";

/// The commit `commit`, by `Plant`, with `subject`, changing each of `files` by a line.
pub fn made(commit: &str, subject: &str, files: &[&str]) -> Made {
    Made {
        commit: commit.to_owned(),
        author: "Plant".to_owned(),
        email: "plant@example.com".to_owned(),
        at: 1_700_000_000,
        subject: subject.to_owned(),
        changed: (files.iter())
            .map(|path| Changed {
                path: (*path).to_owned(),
                added: Some(1),
                removed: Some(0),
            })
            .collect(),
    }
}

/// `git` in which the local `develop` tracks `origin/develop`, of the remote `origin`, which the
/// branch left at [`MERGE_BASE`] and which holds no commit since.
pub fn tracking(git: GitScenario) -> GitScenario {
    git.with_config("remote.origin.url", "https://forge.example/shelf.git")
        .tracking("develop", "origin/develop")
        .base(FETCHED, MERGE_BASE)
        .logging(&format!("{MERGE_BASE}..{FETCHED}"), &[])
}

/// [`tracking`] `git`, in which `origin/develop` holds `moved` since the merge base, the last its
/// tip; `spec/` at the merge base is `based`'s and at the tip `tip`'s; and the branch's own commits
/// since the merge base are [`PINNED`], which changes `spec/`, and [`OWN`], which changes
/// `src/shelf.rs`.
pub fn moved_base(
    git: GitScenario,
    moved: &[Made],
    (based, tip): (&Scratch, &Scratch),
) -> GitScenario {
    let git = tracking(git)
        .made(made(MERGE_BASE, "left", &[]))
        .made(made(PINNED, "Specify", &["spec/loftspec.yaml"]))
        .made(made(OWN, "Shelve books", &["src/shelf.rs"]))
        .logging(&format!("{MERGE_BASE}..{FETCHED}"), moved);
    let tip_commit = moved.last().map_or(MERGE_BASE, |last| last.commit.as_str());
    let git = holding(
        git.base("merged-base", MERGE_BASE),
        ("merged-base", based),
        0x3000,
    );
    holding(git.base("tip", tip_commit), ("tip", tip), 0x4000)
}

/// git as the main's worktree sees it as it reads, its HEAD [`NOW`], and [`PINNED`], the commit
/// that committed its `spec/` as the person approved it, holding the main's `spec/` as it now is.
pub fn main_reading(yard: &Yard) -> GitScenario {
    main_reading_beside(yard, &[])
}

/// [`main_reading`], with each of `others` a worktree on its branch.
pub fn main_reading_beside(yard: &Yard, others: &[(&Scratch, &str)]) -> GitScenario {
    let git = super::shipping::main_git(yard, others).base("HEAD", NOW);
    holding(
        git.base("pinned", PINNED),
        ("pinned", &yard.scratch),
        0x2000,
    )
}

/// Drops the main's task `id` of the sub-assembly numbered `number`, serving `serves`.
pub fn dropped(yard: &Yard, (id, number, serves): (&str, u32, &str)) {
    let mut task = task(id, Some(number), &[serves]);
    task["state"] = json!("dropped");
    task["reason"] = json!("Left to a later feature.");
    let written = yard.write("s1", &json!([task]).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// Drops the main's tasks of both sub-assemblies of the split of [`super::main_planned`], so that
/// no part of it waits on the main's approved spec diff and a move touches the main only by what
/// its spec diff and its answer hold.
pub fn parts_dropped(yard: &Yard) {
    dropped(yard, ("shelf", 1, ADDED));
    dropped(yard, ("share", 2, SERVED));
}

/// Where the branch stands against its base, as a read gives it.
pub fn behind_in(read: &Value) -> &Value {
    &read["yardLog"]["assembly"]["behind"]
}

/// The entry of `list` under `behind` whose `field` is `value`.
pub fn entry<'a>(behind: &'a Value, list: &str, (field, value): (&str, &str)) -> &'a Value {
    (behind[list].as_array().into_iter().flatten())
        .find(|entry| entry[field] == value)
        .unwrap_or_else(|| panic!("no {list} entry with {field} {value}: {behind}"))
}

/// The file of the criterion [`ABSENT`], from the top of the worktree.
pub const ABSENT_PATH: &str = "spec/products/reading-list/shelf/remove-a-book.yaml";

/// The name of the criterion [`ABSENT`] as [`absent_changed`] leaves it.
pub const ABSENT_NAME: &str =
    "Removing an absent book reports the book as absent and changes nothing at all.";

/// Changes the criterion [`ABSENT`], beneath the Reading List, which an Assembly's answer names.
pub fn absent_changed(scratch: &Scratch) {
    scratch.edit(ABSENT_FILE, "changes nothing.", "changes nothing at all.");
}

/// An Assembly with no split at QA, in a tree that holds the Reading List, whose answer names the
/// Reading List, its stage `qa` active for session `s1` and declaring [`CHECK`].
pub fn at_qa() -> Yard {
    let yard = planned(Yard::with_spec());
    let qa = json!([{"id": "build", "kind": "stage", "title": "build", "status": "done"},
                     {"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                      "checks": [CHECK]},
                     work("done")]);
    let written = yard.write("s1", &qa.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// `git`, in which `origin/develop` holds since the merge base [`TIP`], which changes `files`, with
/// `spec/` at it as `tip` leaves the Reading List; the base holds [`TIP`], and the branch holds it
/// where `held` says.
pub fn moved_by(
    git: GitScenario,
    files: &[&str],
    tip: impl Fn(&Scratch),
    held: bool,
) -> GitScenario {
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    moved_base(git, &[made(TIP, "Lend books", files)], (&based, &tipped))
        .ancestry(TIP, FETCHED, true)
        .ancestry(TIP, "HEAD", held)
        .ancestry(TIP, TIP, true)
}

/// [`moved_by`] with a move that changes `src/shelf.rs`, which the branch changes too, and the
/// criterion [`ABSENT`]: it touches the Assembly by both.
pub fn touching(git: GitScenario, held: bool) -> GitScenario {
    moved_by(git, &["src/shelf.rs", ABSENT_PATH], absent_changed, held)
}

/// [`touching`] `git`, whose branch does not hold [`TIP`], in which [`TIP`] holds the base both by
/// the name an agent gives it, [`BASE`], and as the local `develop`, so that a base-move answer for
/// [`TIP`] chooses a rebase of either.
pub fn touching_to_tip(git: GitScenario) -> GitScenario {
    (touching(git, false).ancestry(BASE, TIP, true)).ancestry("develop", TIP, true)
}

/// The base as git last fetched it, as an agent names it.
pub const BASE: &str = "origin/develop";

/// An Assembly at Build whose plan the person approved, in a repository whose local `develop`
/// tracks `origin/develop`.
pub fn at_build() -> Yard {
    let mut yard = planned(Yard::with_spec());
    yard.git = tracking(yard.git.clone());
    yard
}

/// [`at_build`] with no task active, whose base moved by [`TIP`], a commit the branch lacks that
/// changes files and no spec node of what was agreed.
pub fn moved_at_build() -> Yard {
    let mut yard = at_build();
    let files = ["src/shelf.rs", "src/lend.rs", "spec/loftspec.yaml"];
    yard.git = moved_by(yard.git.clone(), &files, |_| {}, false);
    yard
}

/// The base-move question `id` of the stage `stage` that names `commit`.
pub fn asking(id: &str, stage: &str, commit: &str) -> Value {
    json!([{"id": id, "kind": "question", "stage": stage, "header": "Base",
            "prompt": "The base moved: how does the Assembly go on?", "baseMove": commit}])
}

/// The labels of the options of the question `id`, as `read` gives it.
pub fn labels(read: &Value, id: &str) -> Vec<String> {
    let options = block(read, id)["version"]["body"]["options"].clone();
    (options.as_array().into_iter().flatten())
        .map(|option| option["label"].as_str().unwrap().to_owned())
        .collect()
}

/// The person answers the question `id` of `yard` with `label` in the terminal.
pub fn answered_with(yard: &Yard, id: &str, label: &str) {
    let answers = json!([{"block": id, "labels": [label]}]).to_string();
    let answered = yard.answer("s1", &answers);
    assert_eq!(answered["outcome"], "answered", "{answered}");
}

/// The messages that refuse `loft yard <args>` in `yard`, with `input` where it is given and
/// printing the document of `command`, no file of the tree changing.
pub fn refused(yard: &Yard, (command, args): (&str, &[&str]), input: Option<&str>) -> Vec<String> {
    let before = snapshot(&yard.scratch.0);
    let output = match input {
        Some(input) => yard.run_with(args, input),
        None => yard.run(args),
    };
    assert_eq!(output.status.code(), Some(1), "{args:?}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let refused = document(command, &output);
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

/// Whether one of `messages` holds each of `words`.
pub fn says(messages: &[String], words: &[&str]) -> bool {
    (messages.iter()).any(|message| words.iter().all(|word| message.contains(word)))
}
