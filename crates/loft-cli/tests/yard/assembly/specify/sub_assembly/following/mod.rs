//! A split feature following its base (the Feature "Follow the base"), with git as the simulator
//! scripts it: a read of an Assembly gives where its branch stands against its base as git last
//! fetched it, and what the move touches; and a read of a main, or of a sub-assembly of it at
//! work, gives each recorded merge of a sub-assembly of that main that moved the base.

mod behind;
mod merges;
mod touched;

use serde_json::Value;
use software_plant::GitScenario;
use software_plant::git::{Changed, Made};

use super::{holding, pinned_at};
use crate::common::Scratch;
use crate::common::yard::Yard;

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
/// tip; `spec/` at the merge base is `based`'s and at the tip `tip`'s; and the branch's own commit
/// since the merge base, [`OWN`], changes `src/shelf.rs`.
pub fn moved_base(
    git: GitScenario,
    moved: &[Made],
    (based, tip): (&Scratch, &Scratch),
) -> GitScenario {
    let git = tracking(git)
        .made(made(MERGE_BASE, "left", &[]))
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

/// git as the main's worktree sees it as it reads, its HEAD [`NOW`], and the commit at which it
/// pinned its approved spec diff holding the main's `spec/` as it now is.
pub fn main_reading(yard: &Yard) -> GitScenario {
    let pinned = pinned_at(yard);
    let git = super::shipping::main_git(yard, &[]).base("HEAD", NOW);
    holding(
        git.base("pinned", &pinned),
        ("pinned", &yard.scratch),
        0x2000,
    )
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
