//! The git contract for the calls the branch check makes: each scenario builds a history with
//! real git in a scratch repository and scripts the simulator with the same state, and the check
//! must read the same history, or refuse alike, through both.

use std::fs;
use std::path::Path;

use loft_ports::git::{BaseRefusal, Git};
use plant_branch_rules::{Changelog, Commit, read};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};

use crate::fixture::{CHANGELOG, MANIFEST, Scratch, simulated, titled, with_parents};

const AFTER: &str = "# Changelog\n\n## 3.0.0 (2026-12-08)\n\n## 2.4.4 (2026-12-01)\n";

fn put(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// Commits everything in `dir` with `subject`, and gives the commit.
fn commit(dir: &Path, subject: &str) -> String {
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", subject]);
    let head = git_output(dir, &["rev-parse", "HEAD"]).stdout;
    String::from_utf8(head).unwrap().trim().to_owned()
}

fn real() -> Git {
    Git::from_command(real_git)
}

fn develop() -> Vec<String> {
    vec!["develop".to_owned()]
}

/// The merge base of the branch and `develop`, and the branch's own commits, each after its
/// parents as real git orders them.
struct Built {
    base: String,
    commits: Vec<Commit>,
}

/// A repository on `feature`, which left `develop` at a commit holding the changelog and
/// `loft`'s manifest. The branch changes the specification, then code; `topic` leaves it there
/// and changes a document while `feature` merges `develop`, which moved on meanwhile, so that
/// `develop`'s tip is the merge base; `feature` then merges `topic` and adds an entry to the
/// changelog.
fn history(root: &Path) -> Built {
    git(root, &["init", "--quiet", "-b", "develop"]);
    put(root, "CHANGELOG.md", CHANGELOG);
    put(root, "crates/loft-cli/Cargo.toml", MANIFEST);
    commit(root, "start");
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    put(root, "spec/a.yaml", "a: 1\n");
    let spec = commit(root, "spec: a");
    git(root, &["checkout", "--quiet", "develop"]);
    put(root, "develop.txt", "moved on\n");
    let base = commit(root, "develop moves on");
    git(root, &["checkout", "--quiet", "feature"]);
    put(root, "crates/x/src/lib.rs", "// x\n");
    put(root, "docs/x.md", "x\n");
    let code = commit(root, "feat: x");
    git(root, &["checkout", "--quiet", "-b", "topic"]);
    put(root, "docs/topic.md", "topic\n");
    let topic = commit(root, "docs: topic");
    git(root, &["checkout", "--quiet", "feature"]);
    let merge_develop = merged(root, "develop");
    let merge_topic = merged(root, "topic");
    put(root, "CHANGELOG.md", AFTER);
    let entry = commit(root, "docs: an entry");
    let mut changed = with_parents(
        titled(&entry, "docs: an entry", &["CHANGELOG.md"]),
        &[&merge_topic],
    );
    changed.changelog = Some(Changelog {
        before: CHANGELOG.to_owned(),
        after: AFTER.to_owned(),
        version: "2.4.4".to_owned(),
    });
    Built {
        base: base.clone(),
        commits: vec![
            with_parents(titled(&spec, "spec: a", &["spec/a.yaml"]), &["START"]),
            with_parents(
                titled(&code, "feat: x", &["crates/x/src/lib.rs", "docs/x.md"]),
                &[&spec],
            ),
            with_parents(
                titled(&merge_develop, "Merge develop", &[]),
                &[&code, &base],
            ),
            with_parents(titled(&topic, "docs: topic", &["docs/topic.md"]), &[&code]),
            with_parents(
                titled(&merge_topic, "Merge topic", &[]),
                &[&merge_develop, &topic],
            ),
            changed,
        ],
    }
}

/// Merges `branch` into the branch checked out with a commit of its own, and gives the commit.
fn merged(root: &Path, branch: &str) -> String {
    let subject = format!("Merge {branch}");
    git(
        root,
        &["merge", "--quiet", "--no-ff", "-m", &subject, branch],
    );
    let head = git_output(root, &["rev-parse", "HEAD"]).stdout;
    String::from_utf8(head).unwrap().trim().to_owned()
}

/// The simulator's scenario for the same history.
fn scripted(built: &Built) -> GitScenario {
    let mut scenario = GitScenario::clean_on("feature").base("develop", &built.base);
    let entry = built.commits.last().unwrap();
    for commit in &built.commits {
        let files: Vec<&str> = commit.files.iter().map(String::as_str).collect();
        let parents: Vec<&str> = commit.parents.iter().map(String::as_str).collect();
        scenario =
            scenario.committed_from(&built.base, &commit.id, &parents, &commit.subject, &files);
    }
    scenario
        .holding(&entry.parents[0], "CHANGELOG.md", CHANGELOG)
        .holding(&entry.id, "CHANGELOG.md", AFTER)
        .holding(&entry.id, "crates/loft-cli/Cargo.toml", MANIFEST)
}

#[test]
fn real_git_and_the_simulator_give_the_branch_check_the_same_history() {
    let scratch = Scratch::new("contract-history");
    let root = scratch.path().join("repository");
    fs::create_dir_all(&root).unwrap();
    let mut built = history(&root);
    let start = String::from_utf8(git_output(&root, &["rev-parse", "develop~1"]).stdout).unwrap();
    built.commits[0].parents = vec![start.trim().to_owned()];
    let through_git = read(&real(), &root, &develop()).unwrap();
    assert_eq!(
        through_git, built.commits,
        "each commit after its parents; the commit develop holds is not the branch's"
    );
    let simulator = simulated(&scripted(&built), scratch.path());
    assert_eq!(read(&simulator, &root, &develop()).unwrap(), through_git);
    let range = format!("{}..HEAD", built.base);
    let entry = &built.commits[5].id;
    let before = format!("{}:CHANGELOG.md", built.commits[4].id);
    let after = format!("{entry}:CHANGELOG.md");
    let missing = format!("{entry}:nosuch.txt");
    let calls: [&[&str]; 4] = [
        &[
            "log",
            "--reverse",
            "--topo-order",
            "-z",
            "--format=%H%x09%P%x09%s",
            &range,
        ],
        &["show", &before],
        &["show", &after],
        &["show", &missing],
    ];
    for call in calls {
        let real = git_output(&root, call);
        let simulated = simulator.run(&root, call).unwrap();
        assert_eq!(simulated.status.code(), real.status.code(), "{call:?}");
        assert_eq!(simulated.stdout, real.stdout, "{call:?}, byte for byte");
        assert_eq!(simulated.stderr, real.stderr, "{call:?}");
    }
}

#[test]
fn real_git_and_the_simulator_refuse_an_unknown_base_and_a_base_with_no_common_ancestor_alike() {
    let scratch = Scratch::new("contract-refusals");
    let root = scratch.path().join("repository");
    fs::create_dir_all(&root).unwrap();
    let built = history(&root);
    git(&root, &["checkout", "--quiet", "--orphan", "orphan"]);
    git(&root, &["commit", "--quiet", "-m", "orphan"]);
    git(&root, &["checkout", "--quiet", "feature"]);
    let simulator = simulated(&scripted(&built).unrelated("orphan"), scratch.path());
    for (base, refusal) in [
        ("nosuch", BaseRefusal::UnknownBase("nosuch".to_owned())),
        ("orphan", BaseRefusal::NoCommonAncestor("orphan".to_owned())),
    ] {
        assert_eq!(
            read(&real(), &root, &[base.to_owned()]),
            Err(refusal.clone())
        );
        assert_eq!(read(&simulator, &root, &[base.to_owned()]), Err(refusal));
    }
}

#[test]
fn real_git_and_the_simulator_refuse_a_directory_outside_any_repository_alike() {
    let scratch = Scratch::new("contract-outside");
    let outside = scratch.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    let simulator = simulated(&GitScenario::outside_repository(), scratch.path());
    assert_eq!(
        read(&real(), &outside, &develop()),
        Err(BaseRefusal::NoRepository)
    );
    assert_eq!(
        read(&simulator, &outside, &develop()),
        Err(BaseRefusal::NoRepository)
    );
}
