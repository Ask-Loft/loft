//! Where a session of the Copilot runtime works: the one directory its hook names, by its real path
//! and within its own worktree, whatever directory the hook runs in.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{
    HOOK, PROJECT_DIR, answered, assert_refused, but, context, context_of, open, prompt, refused,
    reply, root, run_under, start, stopped, untouched, with,
};
use crate::common::Scratch;
use crate::common::yard::Yard;
use crate::yard::grok_build::kept;

/// The start of session `s2` in `dir`.
fn placed(yard: &Yard, dir: &Path) -> Value {
    but(&start(yard, "s2"), "cwd", json!(dir))
}

/// Makes the directory `path` of the scratch tree, and gives it by its real path.
fn directory(yard: &Yard, path: &str) -> std::path::PathBuf {
    let dir = yard.scratch.0.join(path);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[test]
fn an_absent_relative_or_unresolvable_directory_is_refused_before_anything_is_read_or_written() {
    untouched(|yard| {
        let top = root(yard);
        let file = yard.scratch.0.join("file");
        fs::write(&file, "").unwrap();
        for hook in [start(yard, "s2"), prompt(yard, "s2", "Use Yard")] {
            refused(yard, &with(hook.clone(), &[("cwd", None)]));
            for cwd in [
                json!(null),
                json!(3),
                json!([top]),
                json!(""),
                json!("."),
                json!("src"),
                json!("~/src"),
                json!("SECRET"),
                json!(format!("{top}/no-such-directory")),
                json!(file),
            ] {
                refused(yard, &but(&hook, "cwd", cwd));
            }
        }
        fs::remove_file(file).unwrap();
    });
}

#[test]
fn the_hook_s_own_directory_is_read_wherever_loft_runs() {
    let mut yard = open();
    let below = directory(&yard, "src/deep");
    yard.git = yard.git.clone().below("src/deep/");
    let elsewhere = Scratch::empty();
    for from in [&elsewhere.0, &yard.scratch.0] {
        let hook = yard.scratch.home().join("hook.json");
        fs::write(&hook, placed(&yard, &below).to_string()).unwrap();
        let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
        command.current_dir(from).arg("yard").args(HOOK);
        command.arg("--input").arg(hook).args(["--format", "json"]);
        let output = command.output().unwrap();
        let text = context_of(&answered(&output));
        assert!(text.contains("Yard Log is open, at revision 1"), "{text}");
        assert!(text.contains(&root(&yard)), "{text}");
    }
    // Nor does the tree it runs in serve a session that works in none.
    let outside = placed(&yard, &elsewhere.0.canonicalize().unwrap());
    assert_eq!(reply(&yard, &outside), json!({}));
}

#[test]
fn a_project_directory_is_taken_only_at_or_above_the_working_directory() {
    untouched(|yard| {
        let top = directory(yard, "");
        let [src, deep] = ["src", "src/deep"].map(|dir| directory(yard, dir));
        let beside = directory(yard, "src-other");
        let file = top.join("file");
        fs::write(&file, "").unwrap();
        let hook = placed(yard, &src);
        for project in [
            deep.to_str().unwrap(),
            beside.to_str().unwrap(),
            file.to_str().unwrap(),
            top.join("no-such-directory").to_str().unwrap(),
            "",
            ".",
            "src",
            "SECRET",
        ] {
            let output = run_under(yard, &hook, &[(PROJECT_DIR, project)]);
            assert_refused(&output, project);
        }
        let project = [(PROJECT_DIR, src.to_str().unwrap())];
        let output = run_under(yard, &placed(yard, &beside), &project);
        assert_refused(&output, "a sibling whose name starts like the project's");
        // Every hook is held to it.
        let asks = with(prompt(yard, "s2", "Use Yard"), &[("cwd", Some(json!(src)))]);
        let output = run_under(yard, &asks, &[(PROJECT_DIR, deep.to_str().unwrap())]);
        assert_refused(&output, "a prompt");
        fs::remove_file(file).unwrap();
    });
    let mut yard = open();
    let [top, src] = ["", "src"].map(|dir| directory(&yard, dir));
    yard.git = yard.git.clone().below("src/");
    for project in [&top, &src] {
        let project = [(PROJECT_DIR, project.to_str().unwrap())];
        let output = run_under(&yard, &placed(&yard, &src), &project);
        let text = context_of(&answered(&output));
        assert!(text.contains("Yard Log is open"), "{text}");
    }
}

#[cfg(unix)]
#[test]
fn links_are_followed_before_the_directory_is_held_to_its_project_and_its_tree() {
    use std::os::unix::fs::symlink;
    let outside = Scratch::empty();
    let outside = outside.0.canonicalize().unwrap();
    let yard = open();
    let [top, src] = ["", "src"].map(|dir| directory(&yard, dir));
    symlink(&outside, top.join("out")).unwrap();
    symlink(&top, outside.join("in")).unwrap();
    let under = |cwd: &Path, project: &Path| {
        let project = [(PROJECT_DIR, project.to_str().unwrap())];
        run_under(&yard, &placed(&yard, cwd), &project)
    };
    for escaping in [top.join("out"), src.join("../out")] {
        assert_refused(&under(&escaping, &top), "a link out of the project");
        // With no project named, the link leads to a tree that does not use Loft.
        assert_eq!(reply(&yard, &placed(&yard, &escaping)), json!({}));
    }
    assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
    // Reached through a link, the project and the directory are what they are.
    let linked = outside.join("in");
    for (cwd, project) in [(&top, &linked), (&linked, &top)] {
        let text = context_of(&answered(&under(cwd, project)));
        assert!(text.contains("Yard Log is open"), "{text}");
    }
}

#[test]
fn a_repository_nested_in_the_project_is_served_by_what_it_holds_itself() {
    let yard = open();
    let nested = directory(&yard, "nested");
    fs::create_dir(nested.join(".git")).unwrap();
    let below = directory(&yard, "nested/src");
    let before = kept(&yard);
    let project = root(&yard);
    let project = [(PROJECT_DIR, project.as_str())];
    let start = |dir: &Path| answered(&run_under(&yard, &placed(&yard, dir), &project));
    for dir in [&nested, &below] {
        assert_eq!(start(dir), json!({}), "{}", dir.display());
    }
    assert_eq!(kept(&yard), before, "a file was written");
    fs::write(nested.join("loft.lock.json"), "{}").unwrap();
    context_of(&start(&below));
}

#[test]
fn a_session_in_a_tree_that_does_not_use_loft_leaves_no_file_no_server_and_no_activity() {
    let mut yard = Yard::new();
    let before = kept(&yard);
    for git in [yard.git.clone(), GitScenario::outside_repository()] {
        yard.git = git;
        for hook in [
            start(&yard, "s2"),
            prompt(&yard, "s2", "Use Yard"),
            prompt(&yard, "s2", "Go on"),
        ] {
            assert_eq!(reply(&yard, &hook), json!({}), "{hook}");
        }
        assert_eq!(kept(&yard), before, "a file was written");
        assert!(!yard.scratch.home().join(".yard").exists(), "~/.yard/");
        assert!(!yard.scratch.0.join(".git").exists(), "git's directory");
    }
    // Turned on there, the same start is served.
    let yard = Yard::opted_in();
    stopped(&yard);
    let text = context(&yard, &start(&yard, "s2"));
    assert!(text.contains("no Yard Log yet"), "{text}");
}
