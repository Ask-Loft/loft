//! The check as it ships, run over the workspace it belongs to with the Software Plant's
//! rust-analyzer simulator as its only search path: it runs rust-analyzer once for each platform
//! through its indexing port, in a directory of the run's own that it removes, reports what the
//! indexes give, and fails, saying what to do, when rust-analyzer is missing or fails or writes an
//! index that cannot be read or describes nothing.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::{Duration, SystemTime};

use plant_unused_exports::PLATFORMS;
use software_plant::{AnalyzerScenario, InstalledAnalyzer};

use crate::index::{Written, function, symbol};
use crate::scratch::Scratch;

pub const LINUX: &str = "x86_64-unknown-linux-gnu";
const WINDOWS: &str = "x86_64-pc-windows-msvc";
const MACOS: &str = "aarch64-apple-darwin";

/// The workspace the check indexes: the one it belongs to, as it names it.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The directory under which each run of the check claims one of its own.
fn out() -> PathBuf {
    workspace().join("target/unused-exports/")
}

/// The check as it ships, with the simulator of `installed` as its only search path.
fn check(installed: &InstalledAnalyzer) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plant-unused-exports"));
    installed.apply(&mut command);
    command.stdout(Stdio::null()).stderr(Stdio::piped());
    command
}

/// Runs the check once with `installed`, and gives its exit status and its standard error.
fn run(installed: &InstalledAnalyzer) -> (Option<i32>, String) {
    let output = check(installed).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), stderr)
}

/// A scenario in which rust-analyzer writes `index` for each platform.
fn indexing_each(index: &[u8]) -> AnalyzerScenario {
    PLATFORMS
        .iter()
        .fold(AnalyzerScenario::default(), |scenario, target| {
            scenario.indexing(target, index)
        })
}

/// An index of one document that defines nothing, over which the check reports nothing.
fn nothing_exported() -> Vec<u8> {
    Written::default()
        .refer(
            "crates/scripted/src/lib.rs",
            &symbol("scripted", "elsewhere()."),
        )
        .bytes()
}

/// Puts the time `path` was last changed two days back, more than a day as the sweep counts. A
/// time is set through a handle, and Windows gives one that may set it only with the right to
/// write attributes, and one to a directory only with backup semantics.
fn age(path: &Path) {
    let mut options = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS.
        options.access_mode(0x0180).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    options.read(true);
    let file = options.open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_hours(48))
        .unwrap();
}

/// Runs the check once with `installed`, and gives its exit status and whether each of `paths`
/// is left after it, removing each.
fn left_after_run(installed: &InstalledAnalyzer, paths: &[&Path]) -> (Option<i32>, Vec<bool>) {
    let code = run(installed).0;
    let left = paths.iter().map(|path| path.exists()).collect();
    for path in paths {
        let _ = fs::remove_dir_all(path).or_else(|_| fs::remove_file(path));
    }
    (code, left)
}

/// Whether `stderr` holds the check's report, which closes on a line of its own.
fn reported(stderr: &str) -> bool {
    stderr.contains("that no code uses")
}

/// The directory each call wrote its index in: the one that holds the path `--output` names.
fn directories(calls: &[Vec<String>]) -> BTreeSet<PathBuf> {
    calls
        .iter()
        .map(|args| {
            let at = args.iter().position(|arg| arg == "--output").unwrap();
            Path::new(&args[at + 1]).parent().unwrap().to_path_buf()
        })
        .collect()
}

#[test]
fn the_check_runs_rust_analyzer_scip_on_its_search_path_once_for_each_platform_s_target() {
    let scratch = Scratch::new("check-platforms");
    let unused = |line: i32, name: &str| {
        Written::default()
            .define(
                "crates/scripted/src/lib.rs",
                line,
                &function("scripted", name),
            )
            .bytes()
    };
    // The simulator answers a call only for the target that the call's configuration names.
    let installed = AnalyzerScenario::default()
        .indexing("x86_64-unknown-linux-gnu", &unused(1, "on_linux"))
        .indexing("x86_64-pc-windows-msvc", &unused(2, "on_windows"))
        .indexing("aarch64-apple-darwin", &unused(3, "on_macos"))
        .install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        [
            "crates/scripted/src/lib.rs:1: on_linux",
            "crates/scripted/src/lib.rs:2: on_windows",
            "crates/scripted/src/lib.rs:3: on_macos",
            "unused-exports: 3 exported items that no code uses; use or remove each",
        ]
    );
    assert_eq!(code, Some(1));
    let calls = installed.calls();
    assert_eq!(calls.len(), 3, "{calls:?}");
    let out = out();
    for args in &calls {
        let shape: Vec<&str> = [0, 2, 4].map(|at| args[at].as_str()).to_vec();
        assert_eq!(
            shape,
            ["scip", "--config-path", "--output"],
            "not `rust-analyzer scip <workspace> --config-path <file> --output <file>`: {args:?}"
        );
        assert_eq!(Path::new(&args[1]), workspace());
        assert!(Path::new(&args[3]).starts_with(&out), "{args:?}");
        assert!(Path::new(&args[5]).starts_with(&out), "{args:?}");
    }
}

#[test]
fn the_check_exits_0_when_rust_analyzer_s_indexes_give_no_finding() {
    let scratch = Scratch::new("check-passes");
    let installed = indexing_each(&nothing_exported()).install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(
        stderr,
        "unused-exports: no held crate exports an item that no code uses\n"
    );
    assert_eq!(code, Some(0));
}

#[test]
fn an_index_of_no_document_fails_the_check_and_names_its_platform() {
    let scratch = Scratch::new("check-no-document");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, &nothing_exported())
        .indexing(WINDOWS, &nothing_exported())
        .indexing(MACOS, &Written::default().bytes())
        .install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!("the index for {MACOS} holds no document")),
        "{stderr}"
    );
    assert!(!reported(&stderr), "{stderr}");
}

#[test]
fn with_no_rust_analyzer_on_its_search_path_the_check_exits_1_and_names_its_install() {
    let scratch = Scratch::new("check-missing");
    let installed = AnalyzerScenario::missing().install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("rust-analyzer cannot run"), "{stderr}");
    assert!(
        stderr.contains("rustup component add rust-analyzer"),
        "{stderr}"
    );
    assert!(!reported(&stderr), "{stderr}");
}

#[test]
fn when_rust_analyzer_fails_the_check_exits_1_naming_the_platform_its_error_and_its_install() {
    let scratch = Scratch::new("check-fails");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, &nothing_exported())
        .failing(WINDOWS, 1, "Error: no projects (simulated)\n")
        .indexing(MACOS, &nothing_exported())
        .install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(code, Some(1));
    assert!(stderr.contains(WINDOWS), "{stderr}");
    assert!(
        stderr.contains("Error: no projects (simulated)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("rustup component add rust-analyzer"),
        "{stderr}"
    );
    assert!(!reported(&stderr), "{stderr}");
}

#[test]
fn an_index_that_cannot_be_read_fails_the_check_and_names_its_platform() {
    let scratch = Scratch::new("check-unreadable");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, &nothing_exported())
        .indexing(WINDOWS, &nothing_exported())
        .indexing(MACOS, b"\x0a\xffcut short")
        .install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains(&format!("the index for {MACOS} cannot be read")),
        "{stderr}"
    );
    assert!(!reported(&stderr), "{stderr}");
}

#[test]
fn when_rust_analyzer_exits_0_and_writes_no_index_the_check_fails_and_names_its_platform() {
    let scratch = Scratch::new("check-no-index");
    // A failure scripted with the status 0 and nothing on standard error writes no index.
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, &nothing_exported())
        .indexing(WINDOWS, &nothing_exported())
        .failing(MACOS, 0, "")
        .install(&scratch);
    let (code, stderr) = run(&installed);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!("rust-analyzer wrote no index for {MACOS}")),
        "{stderr}"
    );
    assert!(!reported(&stderr), "{stderr}");
}

#[test]
fn two_runs_at_once_write_their_indexes_in_two_different_directories() {
    let scratch = Scratch::new("check-at-once");
    let installed = indexing_each(&nothing_exported()).install(&scratch);
    let first = check(&installed).spawn().unwrap();
    let second = check(&installed).spawn().unwrap();
    for child in [first, second] {
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    }
    let calls = installed.calls();
    assert_eq!(calls.len(), 6, "{calls:?}");
    assert_eq!(directories(&calls).len(), 2, "{calls:?}");
}

#[test]
fn the_directory_of_a_run_is_removed_when_the_run_ends_whether_the_check_passes_or_fails() {
    let scratch = Scratch::new("check-removed");
    let passing = indexing_each(&nothing_exported());
    let failing = passing.clone().failing(LINUX, 1, "Error: no projects\n");
    for (scenario, expected) in [(passing, Some(0)), (failing, Some(1))] {
        let installed = scenario.install(&scratch);
        assert_eq!(run(&installed).0, expected);
        let directories = directories(&installed.calls());
        assert_eq!(directories.len(), 1, "{directories:?}");
        for directory in directories {
            assert!(directory.starts_with(out()));
            assert!(!directory.exists(), "{} is left", directory.display());
        }
    }
}

#[test]
fn a_run_removes_a_directory_more_than_a_day_old_and_leaves_a_younger_one() {
    let scratch = Scratch::new("check-sweep");
    let installed = indexing_each(&nothing_exported()).install(&scratch);
    let left = |which: &str| {
        let dir = out().join(format!("left-{which}-{}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{LINUX}.scip")), b"").unwrap();
        dir
    };
    let (old, young) = (left("old"), left("young"));
    age(&old);
    assert_eq!(
        left_after_run(&installed, &[&old, &young]),
        (Some(0), vec![false, true])
    );
}

#[test]
fn a_run_removes_a_file_more_than_a_day_old_such_as_an_index_of_the_earlier_layout() {
    let scratch = Scratch::new("check-sweep-files");
    let installed = indexing_each(&nothing_exported()).install(&scratch);
    fs::create_dir_all(out()).unwrap();
    // Before each run had a directory of its own, each platform's index and configuration lay
    // in `target/unused-exports/` itself.
    let [index, config] =
        [format!("{LINUX}.scip"), format!("{LINUX}.json")].map(|name| out().join(name));
    let young = out().join(format!("left-young-{}.json", process::id()));
    for file in [&index, &config, &young] {
        fs::write(file, b"").unwrap();
    }
    age(&index);
    age(&config);
    assert_eq!(
        left_after_run(&installed, &[&index, &config, &young]),
        (Some(0), vec![false, false, true])
    );
}

/// The check, started through a shell that `exec`s it, keeps the shell's process number, so the
/// name its run would give its directory is known before it starts and can be taken first.
#[cfg(unix)]
#[test]
fn a_run_whose_directory_name_is_taken_writes_its_indexes_in_another_and_leaves_that_one() {
    let scratch = Scratch::new("check-taken");
    let installed = indexing_each(&nothing_exported()).install(&scratch);
    fs::create_dir_all(out()).unwrap();
    let mut shell = Command::new("/bin/sh");
    installed.apply(&mut shell);
    let child = shell
        .arg("-c")
        .arg(r#"/bin/mkdir "$1/$$-0" && /usr/bin/touch "$1/$$-0/kept" && exec "$2""#)
        .args(["sh".as_ref(), out().as_os_str()])
        .arg(env!("CARGO_BIN_EXE_plant-unused-exports"))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let taken = out().join(format!("{}-0", child.id()));
    let claimed = out().join(format!("{}-1", child.id()));
    let output = child.wait_with_output().unwrap();
    let kept = taken.join("kept").exists();
    let _ = fs::remove_dir_all(&taken);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(kept, "the directory found is left as it is");
    assert_eq!(
        directories(&installed.calls()),
        BTreeSet::from([claimed.clone()])
    );
    assert!(!claimed.exists(), "{} is left", claimed.display());
}

#[test]
fn no_module_of_the_check_but_its_indexing_port_runs_a_program() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut runners = Vec::new();
    let mut dirs = vec![src.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let runs = text.contains("Command::new(")
                || text.contains("process::Command")
                || text.contains(".spawn()");
            if runs {
                let name = path.strip_prefix(&src).unwrap().to_string_lossy();
                runners.push(name.into_owned());
            }
        }
    }
    assert_eq!(runners, ["analyzer.rs"]);
}
