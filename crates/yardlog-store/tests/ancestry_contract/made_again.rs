//! A branch that was deleted and made again to go on with the same work, from the base branch that
//! already held its Yard Log, which a branch cut from it brought there first, or from a commit of its
//! own: it is no later branch of its name. Real git and the simulator must tell the store alike that
//! none was merged, and which head a base branch took over.

use std::collections::BTreeMap;

use super::stood_on::{Merged, scripted, told_alike};
use super::{Built, branch, id, root};
use crate::common::{OURS, Scratch, initialized, root_file, simulated};
use software_plant::real_git::real_git;
use yardlog_store::ancestry::Heads;
use yardlog_store::git::YardGit;

/// The name of each Yard Log's own branch, below `feat/`, that `main` holds the Yard Log of though
/// git shows no merge of the branch.
const UNMERGED: [&str; 10] = [
    // It was made again from `main`, and reset to the commit it was at.
    "reset",
    // It was made again from `main`, and the commit it was at was merged into it.
    "merged-in",
    // It was made again from `main`, reset to the remote's copy of it, and `main` was merged into it.
    "returned",
    // It was rebased onto `main` in another clone. It was made again from `main` here, and took that
    // over with a pull.
    "caught-up",
    // So was this one, but it merged the remote's copy of it.
    "merged-copy",
    // So was this one, but it was forced to the remote's copy of it.
    "forced",
    // So was this one, but a fetch moved it to the other clone's.
    "fetched",
    // It was made again from `main`, and wrote more of its Yard Log.
    "written-on",
    // It was made again from its own commit that first wrote its Yard Log, and went on.
    "remade",
    // It was never made again, but moved onto `main` and went on, and its reflog, whose older
    // entries expired, starts with that move.
    "expired",
];

impl Built<'_> {
    /// Makes the remote's copy of the branch of the Yard Log `name` as that branch is, and gives the
    /// copy's name.
    pub(super) fn copied(&self, name: &str) -> String {
        let copy = format!("origin/{}", branch(name));
        self.git(&["update-ref", &format!("refs/remotes/{copy}"), &branch(name)]);
        copy
    }

    /// Deletes the branch of the Yard Log `name`, makes it again from `main`, and gives the commit it
    /// was at.
    fn made_again(&self, name: &str) -> String {
        let was = id(&self.repo, &branch(name));
        self.made_later(name, "main");
        was
    }
}

/// A repository on `main` that holds each Yard Log of [`UNMERGED`], and no commit that merged one's
/// own branch.
fn repository(dir: &Scratch) -> Merged {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    for name in UNMERGED.into_iter().filter(|name| *name != "expired") {
        built.stacked(name);
    }
    built.opened("expired");
    built.cut_and_merged("expired", "expired-next");
    built.take_over(&branch("expired"), "main");
    built.went_on("expired", "more");
    for entry in ["{3}", "{2}"] {
        let entry = format!("refs/heads/{}@{entry}", branch("expired"));
        built.git(&["reflog", "delete", &entry]);
    }
    built.main_went_on("first");
    let was = built.made_again("reset");
    built.onto(&branch("reset"), &["reset", "--quiet", "--hard", &was]);
    let was = built.made_again("merged-in");
    built.onto(&branch("merged-in"), &["merge", "--quiet", "--no-ff", &was]);
    built.made_again("written-on");
    built.wrote("written-on");
    let first = id(&built.repo, &format!("{}~1", branch("remade")));
    built.made_later("remade", &first);
    built.went_on("remade", "other work");
    rebased_elsewhere(&built);
    let (own, copy) = (branch("returned"), built.copied("returned"));
    built.made_again("returned");
    built.onto(&own, &["reset", "--quiet", "--hard", &copy]);
    built.main_went_on("second");
    built.onto(&own, &["merge", "--quiet", "--no-ff", "main"]);
    built.git(&["switch", "--quiet", "main"]);
    (built.repo, BTreeMap::new())
}

/// Rebases the branches of four Yard Logs onto `main` in another clone, makes each again from
/// `main` here, and moves it to what the other clone made of it, in a way of its own.
fn rebased_elsewhere(built: &Built) {
    let names = ["caught-up", "merged-copy", "forced", "fetched"];
    for name in names {
        built.based(name);
    }
    built.git(&["clone", "--quiet", "--bare", ".", "../elsewhere"]);
    let copies = ["merged-copy", "forced"].map(|name| built.copied(name));
    for name in names {
        built.made_again(name);
    }
    built.take_over(&branch("merged-copy"), &copies[0]);
    built.git(&["switch", "--quiet", "main"]);
    built.git(&[
        "branch",
        "--quiet",
        "--force",
        &branch("forced"),
        &copies[1],
    ]);
    let fetched = branch("fetched");
    let refspec = format!("{fetched}:{fetched}");
    built.git(&["fetch", "--quiet", "../elsewhere", &refspec]);
    let own = branch("caught-up");
    built.onto(
        &own,
        &["pull", "--quiet", "--ff-only", "../elsewhere", &own],
    );
}

#[test]
fn a_branch_made_again_to_go_on_with_its_work_was_not_merged_with_one_cut_from_it() {
    told_alike(repository, &UNMERGED);
}

#[test]
fn a_branch_made_again_at_a_commit_the_base_took_over_gives_way_to_the_head_its_cycle_recorded() {
    let (dir, plant) = (Scratch::new(), Scratch::new());
    let repo = initialized(&dir, "repo");
    let built = Built { dir: &dir, repo };
    built.commit("start.txt", "start");
    built.opened("x");
    let own = branch("x");
    built.take_over("main", &own);
    let took = id(&built.repo, "main");
    built.main_went_on("first");
    built.made_later("x", &took);
    built.take_over(&own, "main");
    built.went_on("x", "later");
    built.main_went_on("second");
    built.onto(&own, &["merge", "--quiet", "--no-ff", "main"]);
    let (repo, root) = (&built.repo, root_file(&root("x"), OURS));
    for git in [
        YardGit::from_command(real_git),
        simulated(&scripted(repo, &["x"]), &plant.0),
    ] {
        let merge = git.own_merge(repo, "main", &own, &root).unwrap().unwrap();
        for (recorded, told) in [(Some(took.as_str()), Some(took.clone())), (None, None)] {
            let heads = Heads {
                branch: &format!("refs/heads/{own}"),
                recorded,
            };
            let taken = git.took_over(repo, "main", &heads, &root, &merge);
            assert_eq!(taken.unwrap(), told, "{recorded:?}");
        }
    }
}
