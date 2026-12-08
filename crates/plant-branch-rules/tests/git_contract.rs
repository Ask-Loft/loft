//! The git contract for the calls the branch check makes: each scenario builds a history with
//! real git in a scratch repository and scripts the simulator with the same state, and the check
//! must read the same history, or refuse alike, through both.

use std::fs;
use std::path::Path;

use loft_ports::git::{BaseRefusal, Git};
use plant_branch_rules::{Commit, History, read};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};

use crate::fixture::{Scratch, simulated};

const BEFORE: &str = "# Changelog\n\n## 2.4.4 (2026-12-01)\n";
const AFTER: &str = "# Changelog\n\n## 3.0.0 (2026-12-08)\n\n## 2.4.4 (2026-12-01)\n";
const MANIFEST: &str = "[package]\nname = \"loft-cli\"\nversion = \"2.4.4\"\n";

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

/// The merge base of the branch and `develop`, and the branch's own commits that are not merges,
/// oldest first, each with its subject and its files.
struct Built {
    base: String,
    commits: Vec<Commit>,
}

/// A repository on `feature`, which left `develop` at a commit holding the changelog and
/// `loft`'s manifest. The branch changes the specification, then code; merges `develop`, which
/// moved on meanwhile, so that `develop`'s tip is the merge base; and adds an entry to the
/// changelog.
fn history(root: &Path) -> Built {
    git(root, &["init", "--quiet", "-b", "develop"]);
    put(root, "CHANGELOG.md", BEFORE);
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
    git(
        root,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge develop",
            "develop",
        ],
    );
    put(root, "CHANGELOG.md", AFTER);
    let entry = commit(root, "docs: an entry");
    let own = |id: String, subject: &str, files: &[&str]| Commit {
        id,
        subject: subject.to_owned(),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
    };
    Built {
        base,
        commits: vec![
            own(spec, "spec: a", &["spec/a.yaml"]),
            own(code, "feat: x", &["crates/x/src/lib.rs", "docs/x.md"]),
            own(entry, "docs: an entry", &["CHANGELOG.md"]),
        ],
    }
}

/// The simulator's scenario for the same history.
fn scripted(built: &Built) -> GitScenario {
    let mut scenario = GitScenario::clean_on("feature").base("develop", &built.base);
    for commit in &built.commits {
        let files: Vec<&str> = commit.files.iter().map(String::as_str).collect();
        scenario = scenario.committed_after(&built.base, &commit.id, &commit.subject, &files);
    }
    scenario
        .shown(&built.base, "CHANGELOG.md", BEFORE)
        .shown("HEAD", "CHANGELOG.md", AFTER)
        .shown("HEAD", "crates/loft-cli/Cargo.toml", MANIFEST)
}

#[test]
fn real_git_and_the_simulator_give_the_branch_check_the_same_history() {
    let scratch = Scratch::new("contract-history");
    let root = scratch.path().join("repository");
    fs::create_dir_all(&root).unwrap();
    let built = history(&root);
    let through_git = read(&real(), &root, "develop").unwrap();
    assert_eq!(
        through_git,
        History {
            commits: built.commits.clone(),
            changelog_before: BEFORE.to_owned(),
            changelog_after: AFTER.to_owned(),
            version: "2.4.4".to_owned(),
        },
        "neither the merge nor the commit develop holds is the branch's"
    );
    let simulator = simulated(&scripted(&built), scratch.path());
    assert_eq!(read(&simulator, &root, "develop").unwrap(), through_git);
    let range = format!("{}..HEAD", built.base);
    let calls: [&[&str]; 3] = [
        &[
            "log",
            "--reverse",
            "--no-merges",
            "-z",
            "--format=%H%x09%s",
            &range,
        ],
        &["show", "HEAD:CHANGELOG.md"],
        &["show", "HEAD:nosuch.txt"],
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
        assert_eq!(read(&real(), &root, base), Err(refusal.clone()));
        assert_eq!(read(&simulator, &root, base), Err(refusal));
    }
}

#[test]
fn real_git_and_the_simulator_refuse_a_directory_outside_any_repository_alike() {
    let scratch = Scratch::new("contract-outside");
    let outside = scratch.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    let simulator = simulated(&GitScenario::outside_repository(), scratch.path());
    assert_eq!(
        read(&real(), &outside, "develop"),
        Err(BaseRefusal::NoRepository)
    );
    assert_eq!(
        read(&simulator, &outside, "develop"),
        Err(BaseRefusal::NoRepository)
    );
}
