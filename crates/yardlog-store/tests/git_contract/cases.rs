//! The scenarios of the git contract, each built twice, with real git in a scratch repository and
//! as the simulator's scenario, and the calls each one is asked.

use std::path::{Path, PathBuf};

use crate::common::Scratch;
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output};
use yardlog_store::git::{
    COMMON_DIR, CONFIG_BOOL, CONFIG_GET, CURRENT_BRANCH, GIT_PATH, LOCATE, REFLOG, REMOTE_BRANCHES,
    SHOW_REF, TOP_LEVEL, UPSTREAM, VERIFY, YARD_PATHSPEC,
};

/// The blob of a file that holds `root\n`.
const ROOT_BLOB: &str = "d8649da39ddf7910d29982e2f19cd9c0ff5ffe96";

/// The address of the remote `origin`, which no call reaches.
const ORIGIN: &str = "https://example.com/shelf.git";

/// The address of the remote `up`, which no call reaches.
const UP: &str = "https://example.com/up.git";

/// A repository whose top level is `dir/repo`, holding `.yard/main/yardlog.yaml` committed on
/// `main`, and the directory the calls run in.
pub fn committed(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/.yard/main/yardlog.yaml", "root\n");
    dir.put("repo/sub/deep/file", "x\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "start"]);
    repo
}

/// The reflog of `main`, and of `HEAD`, once `committed` made its one commit.
const STARTED: [&str; 1] = ["commit (initial): start"];

/// The entry of the reflog of `HEAD` that `git switch -c topic` writes on `main`.
const MAIN_TO_TOPIC: &str = "checkout: moving from main to topic";

fn clean(_: &Path) -> GitScenario {
    GitScenario::clean_on("main")
        .holding("HEAD", ".yard/main/yardlog.yaml", ROOT_BLOB)
        .with_reflog("main", &STARTED)
        .with_head_reflog(&STARTED)
}

/// `committed`, with the remote `origin` at [`ORIGIN`], whose `main` is at `main`.
fn with_origin(dir: &Scratch) -> PathBuf {
    let repo = committed(dir);
    git(&repo, &["remote", "add", "origin", ORIGIN]);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo
}

/// The simulator's [`with_origin`], where `branch` tracks `origin/main`.
fn origin_tracked_by(dir: &Path, branch: &str) -> GitScenario {
    clean(dir)
        .tracking(branch, "origin/main")
        .with_config("remote.origin.url", ORIGIN)
        .with_remote_branch("origin/main")
}

/// `with_origin`, with the remote `up` at [`UP`]: `origin` also has `develop` and `feature`, and
/// `up` has `develop`, none of them a local branch.
pub fn with_remotes(dir: &Scratch) -> PathBuf {
    let repo = with_origin(dir);
    git(&repo, &["remote", "add", "up", UP]);
    for remote in ["origin/develop", "origin/feature", "up/develop"] {
        let reference = format!("refs/remotes/{remote}");
        git(&repo, &["update-ref", &reference, "HEAD"]);
    }
    repo
}

/// The simulator's [`with_remotes`].
pub fn remotes(dir: &Path) -> GitScenario {
    [
        "origin/develop",
        "origin/feature",
        "origin/main",
        "up/develop",
    ]
    .into_iter()
    .fold(clean(dir), GitScenario::with_remote_branch)
    .with_config("remote.origin.url", ORIGIN)
    .with_config("remote.up.url", UP)
}

/// The commit `HEAD` names in the repository [`committed`] built under `dir`.
fn head_of(dir: &Path) -> String {
    let printed = git_output(&dir.join("repo"), &["rev-parse", "HEAD"]).stdout;
    String::from_utf8_lossy(&printed).trim().to_owned()
}

/// `committed`, then `topic` created from `from` by `git switch -c` and checked out.
fn switched(dir: &Scratch, from: &str) -> PathBuf {
    let repo = committed(dir);
    git(&repo, &["switch", "--quiet", "-c", "topic", from]);
    repo
}

/// The simulator's `topic`, created from `main` as `committed` left it, whose reflog is
/// `subjects`.
fn topic(subjects: &[&str]) -> GitScenario {
    GitScenario::clean_on("topic")
        .holding("HEAD", ".yard/main/yardlog.yaml", ROOT_BLOB)
        .with_branch("main")
        .with_reflog("main", &STARTED)
        .with_reflog("topic", subjects)
        .with_head_reflog(&[MAIN_TO_TOPIC, STARTED[0]])
}

/// One scenario: how to build it with real git, giving the directory the calls run in, and the
/// same scenario for the simulator, given the scratch directory.
pub type Case = (
    &'static str,
    fn(&Scratch) -> PathBuf,
    fn(&Path) -> GitScenario,
);

pub const CASES: [Case; 20] = [
    ("clean on main", committed, clean),
    (
        "below the top level",
        |dir| committed(dir).join("sub/deep"),
        |dir| clean(dir).below("sub/deep/"),
    ),
    (
        // git ignores what it does not track: `.yard/` is taken out of the index first.
        "ignoring .yard",
        |dir| {
            let repo = committed(dir);
            dir.put("repo/.gitignore", ".yard/\n");
            git(&repo, &["rm", "-r", "--quiet", "--cached", ".yard"]);
            git(&repo, &["add", ".gitignore"]);
            git(&repo, &["commit", "--quiet", "-m", "ignore"]);
            repo
        },
        |_| {
            GitScenario::clean_on("main")
                .ignoring(YARD_PATHSPEC)
                .with_reflog("main", &["commit: ignore", STARTED[0]])
                .with_head_reflog(&["commit: ignore", STARTED[0]])
        },
    ),
    (
        // A tracked file is not subject to the ignore rules.
        "ignoring a tracked .yard",
        |dir| {
            let repo = committed(dir);
            dir.put("repo/.gitignore", ".yard/\n");
            repo
        },
        clean,
    ),
    (
        "with a person",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["config", "--local", "user.name", "Ada"]);
            git(
                &repo,
                &["config", "--local", "user.email", "ada@example.com"],
            );
            repo
        },
        |dir| {
            clean(dir)
                .with_config("user.name", "Ada")
                .with_config("user.email", "ada@example.com")
        },
    ),
    (
        "detached",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["checkout", "--quiet", "--detach"]);
            repo
        },
        |dir| {
            clean(dir)
                .detached()
                .with_branch("main")
                .with_head_reflog(&["checkout: moving from main to HEAD", STARTED[0]])
        },
    ),
    (
        "a linked worktree",
        |dir| {
            let repo = committed(dir);
            git(
                &repo,
                &["worktree", "add", "--quiet", "-b", "other", "../wt"],
            );
            dir.0.join("wt")
        },
        |dir| {
            let common = dir.join("repo/.git");
            GitScenario::clean_on("other")
                .holding("HEAD", ".yard/main/yardlog.yaml", ROOT_BLOB)
                .with_branch("main")
                .with_reflog("main", &STARTED)
                .with_reflog("other", &["branch: Created from HEAD"])
                .with_head_reflog(&["reset: moving to HEAD", ""])
                .common_dir(
                    &common.to_string_lossy(),
                    &common.join("worktrees/wt").to_string_lossy(),
                )
        },
    ),
    (
        "outside a repository",
        |dir| dir.0.clone(),
        |_| GitScenario::outside_repository(),
    ),
    (
        "cut from a local branch",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["branch", "feat"]);
            git(&repo, &["switch", "--quiet", "-c", "topic", "feat"]);
            repo
        },
        |_| {
            topic(&["branch: Created from feat"])
                .with_branch("feat")
                .with_reflog("feat", &["branch: Created from main"])
        },
    ),
    (
        "cut from a revision that names no branch",
        |dir| switched(dir, "HEAD~0"),
        |_| topic(&["branch: Created from HEAD~0"]),
    ),
    (
        "cut from a branch, its reflog emptied",
        |dir| {
            let repo = switched(dir, "main");
            git(
                &repo,
                &["reflog", "delete", "--rewrite", "refs/heads/topic@{0}"],
            );
            repo
        },
        |_| topic(&[]),
    ),
    (
        "turning Yard Client on",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["config", "--local", "loft.yard", "Yes"]);
            repo
        },
        |dir| clean(dir).with_config("loft.yard", "Yes"),
    ),
    (
        "with an empty flag",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["config", "--local", "loft.yard", ""]);
            repo
        },
        |dir| clean(dir).with_config("loft.yard", ""),
    ),
    (
        "with a flag that is no boolean",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["config", "--local", "loft.yard", "maybe"]);
            repo
        },
        |dir| clean(dir).with_config("loft.yard", "maybe"),
    ),
    (
        "tracking a remote branch",
        |dir| {
            let repo = with_origin(dir);
            git(
                &repo,
                &["branch", "--quiet", "--set-upstream-to", "origin/main"],
            );
            repo
        },
        |dir| origin_tracked_by(dir, "main"),
    ),
    (
        "tracking a local branch",
        |dir| {
            let repo = committed(dir);
            git(
                &repo,
                &["switch", "--quiet", "--track", "-c", "topic", "main"],
            );
            repo
        },
        |_| topic(&["branch: Created from main"]).tracking("topic", "main"),
    ),
    (
        "a branch beside the one checked out tracking a remote branch",
        |dir| {
            let repo = with_origin(dir);
            git(
                &repo,
                &["branch", "--quiet", "--track", "side", "origin/main"],
            );
            repo
        },
        |dir| origin_tracked_by(dir, "side"),
    ),
    (
        "cut from HEAD while on a local branch",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["branch", "feat"]);
            git(&repo, &["switch", "--quiet", "feat"]);
            git(&repo, &["switch", "--quiet", "-c", "topic"]);
            repo
        },
        |_| {
            topic(&["branch: Created from HEAD"])
                .with_branch("feat")
                .with_reflog("feat", &["branch: Created from main"])
                .with_head_reflog(&[
                    "checkout: moving from feat to topic",
                    "checkout: moving from main to feat",
                    STARTED[0],
                ])
        },
    ),
    (
        "cut from a detached HEAD",
        |dir| {
            let repo = committed(dir);
            git(&repo, &["checkout", "--quiet", "--detach"]);
            git(&repo, &["switch", "--quiet", "-c", "topic"]);
            repo
        },
        |dir| {
            let from_commit = format!("checkout: moving from {} to topic", head_of(dir));
            topic(&["branch: Created from HEAD"]).with_head_reflog(&[
                &from_commit,
                "checkout: moving from main to HEAD",
                STARTED[0],
            ])
        },
    ),
    (
        "remotes' branches beside the local ones",
        with_remotes,
        remotes,
    ),
];

/// Each call Yard Client makes of git, exactly as the store makes it.
pub fn calls() -> Vec<Vec<&'static str>> {
    let with = |call: &[&'static str], operand: &'static str| {
        call.iter().copied().chain([operand]).collect::<Vec<_>>()
    };
    let reflog = |reference: &'static str| {
        REFLOG
            .iter()
            .copied()
            .chain([reference, "--"])
            .collect::<Vec<_>>()
    };
    vec![
        reflog("refs/heads/main"),
        reflog("refs/heads/topic"),
        reflog("refs/heads/other"),
        reflog("refs/heads/nope"),
        reflog("HEAD"),
        with(&SHOW_REF, "refs/heads/main"),
        with(&SHOW_REF, "refs/heads/feat"),
        with(&SHOW_REF, "refs/heads/topic"),
        with(&SHOW_REF, "refs/heads/HEAD"),
        with(&SHOW_REF, "refs/heads/side"),
        with(&SHOW_REF, "refs/remotes/origin/main"),
        with(&SHOW_REF, "refs/remotes/origin/nope"),
        REMOTE_BRANCHES.to_vec(),
        with(&UPSTREAM, "refs/heads/main"),
        with(&UPSTREAM, "refs/heads/topic"),
        with(&UPSTREAM, "refs/heads/side"),
        with(&UPSTREAM, "refs/heads/nope"),
        with(&CONFIG_GET, "remote.origin.url"),
        with(&CONFIG_GET, "remote.up.url"),
        TOP_LEVEL.to_vec(),
        CURRENT_BRANCH.to_vec(),
        COMMON_DIR.to_vec(),
        with(&GIT_PATH, "yard"),
        LOCATE.to_vec(),
        vec!["check-ignore", "-q", YARD_PATHSPEC],
        with(&CONFIG_GET, "user.name"),
        with(&CONFIG_GET, "user.email"),
        with(&CONFIG_BOOL, "loft.yard"),
        with(&CONFIG_BOOL, "loft.other"),
        with(&VERIFY, "HEAD:.yard/main/yardlog.yaml"),
        with(&VERIFY, "HEAD:.yard/other/yardlog.yaml"),
    ]
}
