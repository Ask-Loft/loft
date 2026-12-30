//! A branch whose merge a merge of its base branch itself holds: `main` merged the branch, a release
//! then merged `main`, and `main` moved to that release, or a pull merged what the remote's `main`
//! held into the local one. That merge brought Yard Log to `main`, and merged only a commit of
//! `main`'s, on whose line the branch was merged and on which the branch stands since. Real git and
//! the simulator must tell the store alike with which commit each Yard Log's own branch was merged.

use std::collections::BTreeMap;

use super::stood_on::{Merged, told_alike};
use super::{Built, branch};
use crate::common::{Scratch, initialized};
use yardlog_store::ancestry::Arrival;

/// The name of each Yard Log's own branch, below `feat/`, that was merged into `main` before the
/// release, and which only the release's merge commit shows.
const RELEASED: [&str; 4] = [
    // It was moved onto the tip of `main` that held its merge, and went on.
    "forwarded",
    // It was rebased onto that tip, and went on.
    "rebased",
    // It was deleted, and a later branch of its name, cut from `main`, went on.
    "reused",
    // So was this one, and the next release merged the commit the later branch was cut from.
    "succeeded",
];

/// The name of each Yard Log's own branch, below `feat/`, that a later commit merged.
const LATER: [&str; 4] = [
    // A branch cut from it was merged first. It was rebased onto `main`, which a release then
    // merged, was merged with more of its Yard Log, and was then amended.
    "amended",
    // A branch cut from it was merged first. It was rebased onto `main`, was merged with no more of
    // its Yard Log, and was moved onto `main` once that had gone on.
    "settled",
    // It was merged and moved onto `main` once that had gone on, but this repository has it from the
    // remote's copy: its reflog does not tell which commit was merged.
    "cloned",
    // The remote's `main` merged it, it was moved there and went on, and a pull merged that `main`.
    "pulled",
];

/// A repository on `main` that holds each Yard Log of [`RELEASED`] and [`LATER`], and the commit
/// that merged the branch of each.
fn repository(dir: &Scratch) -> Merged {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    built.git(&["branch", "--quiet", "release"]);
    for name in RELEASED {
        built.opened(name);
        built.merged(name);
    }
    for name in ["amended", "settled"] {
        built.stacked(name);
    }
    built.main_went_on("first");
    built.take_over(&branch("forwarded"), "main");
    built.based("rebased");
    built.made_later("reused", "main");
    for name in ["forwarded", "rebased", "reused"] {
        built.went_on(name, "more");
    }
    built.based("amended");
    built.wrote("amended");
    let release = built.released();
    built.main_went_on("next");
    built.made_later("succeeded", "main");
    built.went_on("succeeded", "more");
    built.released();
    let mut own: BTreeMap<_, _> = RELEASED.map(|name| (name, release.clone())).into();
    own.insert("amended", built.merged("amended"));
    built.amended("amended");
    built.based("settled");
    own.insert("settled", built.merged("settled"));
    built.opened("cloned");
    own.insert("cloned", built.merged("cloned"));
    built.main_went_on("second");
    for name in ["settled", "cloned"] {
        built.take_over(&branch(name), "main");
    }
    let copy = built.copied("cloned");
    built.made_later("cloned", &copy);
    own.insert("pulled", pulled(&built));
    (built.repo, own)
}

/// Makes the Yard Log `pulled`, and gives the commit with which a pull brought it to `main`.
fn pulled(built: &Built) -> Arrival {
    built.opened("pulled");
    built.git(&["branch", "--quiet", "upstream", "main"]);
    let own = branch("pulled");
    built.onto("upstream", &["merge", "--quiet", "--no-ff", &own]);
    built.take_over(&own, "upstream");
    built.went_on("pulled", "more");
    built.main_went_on("third");
    built.onto("main", &["merge", "--quiet", "--no-ff", "upstream"])
}

#[test]
fn a_release_that_merged_the_merge_of_a_branch_shows_the_merge_of_that_branch() {
    told_alike(repository, &RELEASED);
}

#[test]
fn a_branch_moved_since_or_merged_through_a_pull_was_merged_with_the_commit_that_merged_it() {
    told_alike(repository, &LATER);
}
