//! Where a base branch took over a branch's own commits unchanged, as a fast-forward does: the
//! commit that shows the merge is one of the first-parent chain of the branch's head, and that
//! commit is no merge commit or the head the cycle under way recorded at its start already holds
//! it. Real git and the simulator must tell the store alike.

use std::path::{Path, PathBuf};

use super::{Built, branch, bringing, graph, id, root};
use crate::common::{ABSENT, OURS, Scratch, initialized, root_file, root_text, simulated};
use software_plant::GitScenario;
use software_plant::real_git::real_git;
use yardlog_store::ancestry::Heads;
use yardlog_store::git::YardGit;

/// The name of each Yard Log's own branch, below `feat/`.
const LOGS: [&str; 6] = [
    "forwarded",
    "back",
    "squashed",
    "moved",
    "pulled",
    "continued",
];

impl Built<'_> {
    /// Names the commit checked out `name`, by a tag.
    fn mark(&self, name: &str) {
        self.git(&["tag", name]);
    }

    /// Moves the branch `into` to the tip of `from`, whose commits it takes over unchanged.
    fn take_over(&self, into: &str, from: &str) {
        self.onto(into, &["merge", "--quiet", "--ff-only", from]);
    }
}

/// A repository on `main` that holds each of [`LOGS`], a branch that holds none, and a tag at each
/// commit the tests name.
fn repository(dir: &Scratch) -> PathBuf {
    let repo = initialized(dir, "repo");
    let built = Built { dir, repo };
    built.commit("start.txt", "start");
    built.git(&["branch", "--quiet", &branch("empty")]);
    // `main` took it over unchanged, and both went on.
    built.opened("forwarded");
    built.went_on("forwarded", "more");
    built.mark("forwarded-taken");
    built.take_over("main", &branch("forwarded"));
    built.commit("main.txt", "main");
    built.went_on("forwarded", "and more");
    // `main` merged it, and was merged back into it.
    built.opened("back");
    built.merged("back");
    built.onto(&branch("back"), &["merge", "--quiet", "--no-ff", "main"]);
    built.opened("squashed");
    built.squashed("squashed");
    // `main` merged it, and it took over the merge commit unchanged.
    built.opened("moved");
    built.mark("moved-before");
    built.merged("moved");
    built.take_over(&branch("moved"), "main");
    built.mark("moved-after");
    pulled(&built);
    // A branch cut from it was merged first. It took over that merge commit unchanged and went on,
    // with more of its Yard Log, and `main` took it over unchanged.
    built.opened("continued");
    built.cut_and_merged("continued", "continued-next");
    built.take_over(&branch("continued"), "main");
    built.wrote("continued");
    built.went_on("continued", "more");
    built.mark("continued-taken");
    built.take_over("main", &branch("continued"));
    built.commit("main.txt", "yet more");
    built.repo
}

/// Makes the Yard Log `pulled`: another clone of its branch first committed Yard Log. This one
/// committed on the branch, then pulled the other clone's work with a merge, and `main` took the
/// branch over unchanged.
fn pulled(built: &Built) {
    let own = branch("pulled");
    built.git(&["switch", "--quiet", "-c", "elsewhere", "main"]);
    built.commit(&root("pulled"), &root_text(OURS));
    built.git(&["switch", "--quiet", "-c", &own, "main"]);
    built.commit("pulled.txt", "own");
    built.mark("pulled-before");
    built.onto(&own, &["merge", "--quiet", "--no-ff", "elsewhere"]);
    built.went_on("pulled", "more");
    built.mark("pulled-after");
    built.take_over("main", &own);
    built.commit("main.txt", "more");
}

/// What is asked of one Yard Log of `main`'s: its name, the branches that may stand for its
/// Assembly's head, in turn, the tag at the head its cycle recorded, if any, and the tag at the
/// newest commit both hold where `main` took over the branch's own commits.
type Case = (
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    Option<&'static str>,
);

/// The simulator, given the commits of the repository `dir` that [`repository`] made, and how each
/// of [`LOGS`] reached `main` and its own branch.
fn scenario(dir: &Path) -> GitScenario {
    LOGS.into_iter().fold(graph(dir), |scenario, name| {
        let brought = bringing(scenario, dir, "main", name);
        bringing(brought, dir, &branch(name), name)
    })
}

/// Asserts that the store learns each of `cases` from real git and from the simulator, given the
/// same commits.
fn assert_told(cases: &[Case]) {
    let scratch = Scratch::new();
    let dir = repository(&scratch);
    let plant = Scratch::new();
    for git in [
        YardGit::from_command(real_git),
        simulated(&scenario(&dir), &plant.0),
    ] {
        for (name, heads, recorded, took) in cases {
            let root = root_file(&root(name), OURS);
            let names: Vec<String> = (heads.iter())
                .map(|name| format!("refs/heads/{}", branch(name)))
                .collect();
            let recorded = recorded.map(|tag| id(&dir, tag));
            let heads = Heads {
                names: &names.iter().map(String::as_str).collect::<Vec<_>>(),
                recorded: recorded.as_deref(),
            };
            let merge = git.own_merge(&dir, "main", &branch(name), &root);
            let merge = merge.unwrap().unwrap();
            let told = git.took_over(&dir, "main", &heads, &root, &merge);
            let took = took.map(|tag| id(&dir, tag));
            assert_eq!(told.unwrap(), took, "{name}: {heads:?}");
        }
    }
}

#[test]
fn the_base_took_over_a_branch_where_one_commit_of_both_chains_shows_the_merge() {
    let taken = Some("forwarded-taken");
    assert_told(&[
        ("forwarded", &["forwarded"], None, taken),
        // A head Yard Log never reached, as a deleted branch, gives way to the next one.
        ("forwarded", &["missing", "empty", "forwarded"], None, taken),
        ("forwarded", &["missing"], None, None),
        // The branch holds the merge commit, yet not on its first-parent chain.
        ("back", &["back"], None, None),
        // A head that Yard Log reached decides, and the next one is not asked.
        ("back", &["back", "moved"], None, None),
        // A squash brings Yard Log into `main` through a commit of `main`'s own.
        ("squashed", &["squashed"], None, None),
    ]);
}

#[test]
fn the_base_took_over_a_branch_that_went_on_from_the_merge_of_one_cut_from_it() {
    // The merge of the other branch brought Yard Log to both; the branch's own commit that changed
    // it since shows the merge.
    let taken = Some("continued-taken");
    assert_told(&[("continued", &["continued"], None, taken)]);
}

#[test]
fn a_merge_commit_the_branch_took_in_unchanged_is_no_commit_the_base_took_over() {
    assert_told(&[
        // The cycle under way started at the branch's own commit, before the merge commit.
        ("moved", &["moved"], Some("moved-before"), None),
        ("moved", &["moved"], None, None),
        // It started once the branch held the merge commit, as its own.
        (
            "moved",
            &["moved"],
            Some("moved-after"),
            Some("moved-after"),
        ),
    ]);
}

#[test]
fn a_branch_that_pulled_yard_log_in_with_a_merge_before_the_cycle_is_one_the_base_took_over() {
    let after = Some("pulled-after");
    assert_told(&[
        ("pulled", &["pulled"], after, after),
        // A pull in the cycle under way, after the head it recorded, reads as a merge commit.
        ("pulled", &["pulled"], Some("pulled-before"), None),
    ]);
}

#[test]
fn a_branch_named_in_full_is_the_branch_beside_a_tag_of_its_name() {
    let scratch = Scratch::new();
    let repo = initialized(&scratch, "repo");
    let built = Built {
        dir: &scratch,
        repo,
    };
    built.commit("start.txt", "start");
    built.opened("x");
    built.take_over("main", &branch("x"));
    built.git(&["tag", &branch("x"), "HEAD~1"]);
    let git = YardGit::from_command(real_git);
    let root = root_file(&root("x"), OURS);
    let merge = git.reached(&built.repo, "main", &root).unwrap().unwrap();
    let own = id(&built.repo, "main");
    // git reads a name as a tag before a branch.
    for (name, took) in [("feat/x", None), ("refs/heads/feat/x", Some(own))] {
        let heads = Heads {
            names: &[name],
            recorded: None,
        };
        let told = git.took_over(&built.repo, "main", &heads, &root, &merge);
        assert_eq!(told.unwrap(), took, "{name}");
    }
}

#[test]
fn a_head_that_names_a_commit_the_repository_does_not_hold_stands_for_no_head() {
    let scratch = Scratch::new();
    let dir = repository(&scratch);
    let plant = Scratch::new();
    let pulled = format!("refs/heads/{}", branch("pulled"));
    for git in [
        YardGit::from_command(real_git),
        simulated(&scenario(&dir), &plant.0),
    ] {
        let told = |name: &str, names: &[&str], recorded: Option<&str>| {
            let root = root_file(&root(name), OURS);
            let merge = git.own_merge(&dir, "main", &branch(name), &root);
            let heads = Heads { names, recorded };
            let merge = merge.unwrap().unwrap();
            git.took_over(&dir, "main", &heads, &root, &merge).unwrap()
        };
        for absent in ABSENT {
            // A publish once the branch was deleted, in a clone that never held the head the cycle
            // recorded.
            let gone = ["refs/heads/feat/missing", absent];
            assert_eq!(told("forwarded", &gone, Some(absent)), None, "{absent}");
            // A merge commit stays the merge.
            assert_eq!(told("pulled", &[&pulled], Some(absent)), None, "{absent}");
        }
    }
}

#[test]
fn a_branch_that_took_over_a_later_commit_of_the_base_before_the_merge_was_recorded_records_it() {
    let scratch = Scratch::new();
    let repo = initialized(&scratch, "repo");
    let built = Built {
        dir: &scratch,
        repo,
    };
    built.commit("start.txt", "start");
    built.opened("x");
    built.take_over("main", &branch("x"));
    built.commit("main.txt", "later");
    // A history of one line tells no commit of `main`'s own from one of the branch's.
    built.take_over(&branch("x"), "main");
    let git = YardGit::from_command(real_git);
    let root = root_file(&root("x"), OURS);
    let merge = git.own_merge(&built.repo, "main", &branch("x"), &root);
    let own = format!("refs/heads/{}", branch("x"));
    let heads = Heads {
        names: &[&own],
        recorded: None,
    };
    let told = git.took_over(&built.repo, "main", &heads, &root, &merge.unwrap().unwrap());
    assert_eq!(told.unwrap(), Some(id(&built.repo, "main")));
}
