//! The toolchain simulator answers a program of the developer toolchain as its scenario scripts
//! it: by the program's name and the arguments a call starts with, with the scripted status and
//! output, recording each call; an unscripted call fails and names itself.

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};

use software_plant::toolchain::{ToolCall, ToolReply, ToolchainScenario};
use software_plant::toolchain_executable;

/// A fresh directory for one test's scenario, removed when it is dropped.
pub struct Scratch(PathBuf);

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fresh directory for the test `name`.
pub fn scratch(name: &str) -> Scratch {
    let dir =
        std::env::temp_dir().join(format!("software-plant-toolchain-{name}-{}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

/// Runs `program` with `args` from the installed toolchain, in `cwd`.
fn run(
    installed: &software_plant::toolchain::InstalledToolchain,
    program: &str,
    args: &[&str],
    cwd: &Path,
) -> Output {
    let mut command = Command::new(installed.search_path().join(program));
    installed.apply(&mut command);
    command.args(args).current_dir(cwd).output().unwrap()
}

#[test]
fn a_scripted_call_exits_with_its_status_and_prints_its_output() {
    let dir = scratch("scripted");
    let installed = ToolchainScenario::default()
        .answering(
            "cargo",
            &["fmt"],
            ToolReply::exits(1).stdout("diff\n").stderr("unformatted\n"),
        )
        .install(&dir);
    let output = run(
        &installed,
        "cargo",
        &["fmt", "--all", "--", "--check"],
        &dir,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"diff\n");
    assert_eq!(output.stderr, b"unformatted\n");
}

#[test]
fn the_longest_scripted_start_of_the_arguments_answers_a_call() {
    let dir = scratch("longest");
    let installed = ToolchainScenario::default()
        .answering("cargo", &[], ToolReply::exits(0))
        .answering("cargo", &["nextest", "run"], ToolReply::exits(3))
        .install(&dir);
    let nextest = run(
        &installed,
        "cargo",
        &["nextest", "run", "--workspace"],
        &dir,
    );
    let other = run(&installed, "cargo", &["clippy"], &dir);
    assert_eq!(
        (nextest.status.code(), other.status.code()),
        (Some(3), Some(0))
    );
}

#[test]
fn each_call_is_recorded_with_its_program_its_arguments_and_its_directory() {
    let dir = scratch("recorded");
    let work = dir.join("work");
    fs::create_dir_all(&work).unwrap();
    let installed = ToolchainScenario::default()
        .answering("npm", &[], ToolReply::exits(0))
        .answering("cargo", &[], ToolReply::exits(0))
        .install(&dir);
    run(&installed, "npm", &["test"], &work);
    run(&installed, "cargo", &["fmt", "--all"], &dir);
    assert_eq!(
        installed.calls(),
        vec![
            ToolCall {
                program: "npm".to_owned(),
                args: vec!["test".to_owned()],
                dir: work.canonicalize().unwrap(),
            },
            ToolCall {
                program: "cargo".to_owned(),
                args: vec!["fmt".to_owned(), "--all".to_owned()],
                dir: dir.canonicalize().unwrap(),
            },
        ]
    );
}

/// macOS assesses a new executable at its first launch by one of the paths that name it; a file
/// with a path in another test's directory could be assessed by that path once it is removed.
#[cfg(target_os = "macos")]
#[test]
fn on_macos_a_placed_simulator_is_a_file_that_no_other_path_names() {
    use std::os::unix::fs::MetadataExt;

    let dir = scratch("own-file");
    let installed = ToolchainScenario::default()
        .answering("cargo", &[], ToolReply::exits(0))
        .install(&dir);
    let placed = fs::metadata(installed.search_path().join("cargo")).unwrap();
    let analyzer = software_plant::AnalyzerScenario::default().install(&dir.join("analyzer"));
    let analyzer = fs::metadata(analyzer.search_path().join("rust-analyzer")).unwrap();
    assert_eq!((placed.nlink(), analyzer.nlink()), (1, 1));
    let cached = fs::metadata(toolchain_executable()).unwrap();
    assert_eq!(cached.nlink(), 1);
    assert_ne!(placed.ino(), cached.ino());
}

#[test]
fn a_program_the_scenario_does_not_name_is_not_installed() {
    let dir = scratch("absent");
    let installed = ToolchainScenario::default()
        .answering("cargo", &[], ToolReply::exits(0))
        .install(&dir);
    assert!(installed.search_path().join("cargo").is_file());
    assert!(!installed.search_path().join("claude").exists());
}

#[test]
fn installing_a_scenario_again_leaves_only_its_programs_and_the_simulator_whole() {
    let dir = scratch("again");
    let earlier = ToolchainScenario::default()
        .answering("cargo", &[], ToolReply::exits(0))
        .answering("claude", &[], ToolReply::exits(0))
        .install(&dir);
    assert!(earlier.search_path().join("claude").is_file());
    let installed = ToolchainScenario::default()
        .answering("cargo", &[], ToolReply::exits(3))
        .install(&dir);
    assert!(!installed.search_path().join("claude").exists());
    assert_eq!(
        run(&installed, "cargo", &["build"], &dir).status.code(),
        Some(3)
    );
    assert!(fs::metadata(toolchain_executable()).unwrap().len() > 0);
}

#[test]
fn a_placed_simulator_answers_under_the_name_of_its_file() {
    let dir = scratch("placed");
    let installed = ToolchainScenario::default()
        .answering(
            "deslop.sh",
            &[],
            ToolReply::exits(4).stderr("needs deslop\n"),
        )
        .install(&dir);
    let script = dir.join("scripts").join("deslop.sh");
    installed.place(&script);
    let mut command = Command::new(&script);
    installed.apply(&mut command);
    let output = command.current_dir(&dir).output().unwrap();
    assert_eq!(
        (output.status.code(), output.stderr),
        (Some(4), b"needs deslop\n".to_vec())
    );
}

#[test]
fn a_call_the_scenario_does_not_script_exits_2_and_names_the_program_and_its_arguments() {
    let dir = scratch("unscripted");
    let installed = ToolchainScenario::default()
        .answering("cargo", &["fmt"], ToolReply::exits(0))
        .install(&dir);
    let output = run(&installed, "cargo", &["clippy", "--workspace"], &dir);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("`cargo clippy --workspace`"),
        "the message names the call: {stderr}"
    );
}
