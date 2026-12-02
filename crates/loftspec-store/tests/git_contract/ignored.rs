//! The git contract for the files git ignores: each scenario writes ignored files in a scratch
//! repository with real git and scripts the same files for the simulator, and the two must list
//! them under each pathspec alike, byte for byte, and give the repository port the same files
//! under `spec/`.

use std::path::PathBuf;
use std::process::Command;

use loftspec_store::repository::{GitCommand, IGNORED};
use software_plant::GitScenario;

use super::real_git::{git, real_git, reply, simulated};
use crate::common::Scratch;

/// A repository that ignores `*.bak` under `spec/`, all of `spec/tmp/` and `*.o` under `src/`,
/// with `spec/tags.yaml` committed on `main`.
fn ignoring(dir: &Scratch) -> PathBuf {
    dir.put("spec/tags.yaml", "tags\n");
    dir.put(".gitignore", "spec/*.bak\nspec/tmp/\nsrc/*.o\n");
    git(&dir.0, &["init", "--quiet", "-b", "main"]);
    git(&dir.0, &["add", "."]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    dir.0.clone()
}

type Case = (&'static str, fn(&Scratch) -> PathBuf, fn() -> GitScenario);

const CASES: [Case; 3] = [
    ("nothing ignored", ignoring, || {
        GitScenario::clean_on("main")
    }),
    (
        "ignored files under spec, in an ignored directory under it and elsewhere",
        |dir| {
            let root = ignoring(dir);
            dir.put("spec/old.bak", "old\n");
            dir.put("spec/tmp/z.yaml", "z\n");
            dir.put("spec/tmp/a.yaml", "a\n");
            dir.put("src/lib.o", "object\n");
            root
        },
        || {
            GitScenario::clean_on("main")
                .with_ignored_file("spec/old.bak")
                .with_ignored_file("spec/tmp/z.yaml")
                .with_ignored_file("spec/tmp/a.yaml")
                .with_ignored_file("src/lib.o")
        },
    ),
    (
        "an ignored file beside an untracked one, which is not ignored",
        |dir| {
            let root = ignoring(dir);
            dir.put("spec/old.bak", "old\n");
            dir.put("spec/new.yaml", "new\n");
            root
        },
        || {
            GitScenario::clean_on("main")
                .with("??", "spec/new.yaml")
                .with_ignored_file("spec/old.bak")
        },
    ),
];

/// The pathspecs each scenario's listing is given.
const PATHSPECS: [&[&str]; 3] = [&["spec"], &["src", "spec/tmp"], &["."]];

#[test]
fn the_simulator_lists_the_files_git_ignores_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario().install(&plant.0);
        for pathspecs in PATHSPECS {
            let call = [&IGNORED[..], pathspecs].concat();
            let real = real_git()
                .arg("-C")
                .arg(&root)
                .args(&call)
                .output()
                .unwrap();
            let simulated = simulator
                .apply(&mut Command::new("git"))
                .arg("-C")
                .arg(&root)
                .args(&call)
                .output()
                .unwrap();
            assert_eq!(reply(&simulated), reply(&real), "{name}: git {call:?}");
        }
    }
}

#[test]
fn the_port_reads_the_same_ignored_files_under_spec_from_the_simulator_and_real_git() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let real = GitCommand::from_command(real_git);
        let expected = real.ignored_under_spec(&root).unwrap();
        let simulator = simulated(&scenario(), &plant.0);
        assert_eq!(
            simulator.ignored_under_spec(&root).unwrap(),
            expected,
            "{name}"
        );
    }
    let repository = Scratch::new();
    let (_, build, _) = CASES[1];
    let root = build(&repository);
    let real = GitCommand::from_command(real_git);
    assert_eq!(
        real.ignored_under_spec(&root).unwrap(),
        ["spec/old.bak", "spec/tmp/a.yaml", "spec/tmp/z.yaml"],
        "every ignored file under spec/, each by its own path, and none elsewhere"
    );
}

#[test]
fn an_ignored_file_with_a_hidden_component_under_spec_is_not_the_trees() {
    let repository = Scratch::new();
    let root = ignoring(&repository);
    repository.put("spec/.cache/old.bak", "old\n");
    repository.put(".gitignore", "spec/.cache/\n");
    let real = GitCommand::from_command(real_git);
    let listed = real_git()
        .arg("-C")
        .arg(&root)
        .args([&IGNORED[..], &["spec"]].concat())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&listed.stdout),
        "spec/.cache/old.bak\0"
    );
    assert_eq!(
        real.ignored_under_spec(&root).unwrap(),
        Vec::<String>::new()
    );
}
