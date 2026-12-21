//! The rust-analyzer simulator answers `rust-analyzer scip` as its scenario scripts the target
//! that the call's configuration names: it writes the scripted index at the path that `--output`
//! names, or answers the scripted failure, and records each call's arguments. A call it has no
//! answer for exits 2 and names itself, and a scenario without rust-analyzer installs nothing.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use software_plant::{AnalyzerScenario, InstalledAnalyzer};

use crate::toolchain::scratch;

const LINUX: &str = "x86_64-unknown-linux-gnu";
const WINDOWS: &str = "x86_64-pc-windows-msvc";

/// Runs the installed simulator as `rust-analyzer` with `args`.
fn call(installed: &InstalledAnalyzer, args: &[impl AsRef<OsStr>]) -> Output {
    let mut command = Command::new(installed.search_path().join("rust-analyzer"));
    installed.apply(&mut command);
    command.args(args).output().unwrap()
}

/// Writes in `dir` a configuration that names `target`, as the unused-exports check writes one,
/// and gives its path.
fn config(dir: &Path, target: &str) -> String {
    let path = dir.join(format!("{target}.json"));
    fs::write(&path, format!(r#"{{"cargo":{{"target":"{target}"}}}}"#)).unwrap();
    path.to_string_lossy().into_owned()
}

/// The arguments of `rust-analyzer scip` over `/workspace` for `target`, as the unused-exports
/// check makes the call: a configuration written in `dir`, and the index `<target>.scip` there.
fn scip_args(dir: &Path, target: &str) -> Vec<String> {
    let output = dir.join(format!("{target}.scip"));
    [
        "scip",
        "/workspace",
        "--config-path",
        &config(dir, target),
        "--output",
        &output.to_string_lossy(),
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Calls the simulator as [`scip_args`] says, and gives its exit status, the index it wrote, if
/// any, and its standard error.
fn scip(
    installed: &InstalledAnalyzer,
    dir: &Path,
    target: &str,
) -> (Option<i32>, Option<Vec<u8>>, Vec<u8>) {
    let ran = call(installed, &scip_args(dir, target));
    let index = fs::read(dir.join(format!("{target}.scip"))).ok();
    (ran.status.code(), index, ran.stderr)
}

#[test]
fn a_scripted_index_is_written_unchanged_at_the_output_path_and_the_call_exits_0() {
    let dir = scratch("analyzer-index");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, b"\x0a\xffnot an index")
        .install(&dir);
    let output = dir.join("linux.scip");
    let output = output.to_str().unwrap();
    let ran = call(
        &installed,
        &[
            "scip",
            "/workspace",
            "--config-path",
            &config(&dir, LINUX),
            "--output",
            output,
        ],
    );
    assert_eq!(ran.status.code(), Some(0), "{ran:?}");
    assert_eq!(fs::read(output).unwrap(), b"\x0a\xffnot an index");
}

#[test]
fn a_scripted_failure_prints_its_error_exits_with_its_status_and_writes_no_index() {
    let dir = scratch("analyzer-fails");
    let installed = AnalyzerScenario::default()
        .failing(LINUX, 101, "Error: no projects\n")
        .install(&dir);
    assert_eq!(
        scip(&installed, &dir, LINUX),
        (Some(101), None, b"Error: no projects\n".to_vec())
    );
}

#[test]
fn each_target_is_answered_as_the_scenario_scripts_that_target() {
    let dir = scratch("analyzer-targets");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, b"linux")
        .failing(WINDOWS, 1, "windows\n")
        .install(&dir);
    assert_eq!(
        scip(&installed, &dir, LINUX),
        (Some(0), Some(b"linux".to_vec()), Vec::new())
    );
    assert_eq!(
        scip(&installed, &dir, WINDOWS),
        (Some(1), None, b"windows\n".to_vec())
    );
}

#[test]
fn each_call_is_recorded_with_its_arguments_in_order() {
    let dir = scratch("analyzer-calls");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, b"")
        .install(&dir);
    let scip = scip_args(&dir, LINUX);
    call(&installed, &scip);
    call(&installed, &["--version"]);
    assert_eq!(installed.calls(), [scip, vec!["--version".to_owned()]]);
}

#[test]
fn a_scenario_without_rust_analyzer_installs_no_program() {
    let dir = scratch("analyzer-missing");
    let installed = AnalyzerScenario::missing().install(&dir);
    assert!(installed.search_path().is_dir());
    assert_eq!(fs::read_dir(installed.search_path()).unwrap().count(), 0);
    // By its full path: on Windows a lookup by name falls back to the test's own search path.
    let mut command = Command::new(installed.search_path().join("rust-analyzer"));
    installed.apply(&mut command);
    let error = command.arg("--version").output().unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_call_for_a_target_the_scenario_does_not_script_exits_2_and_names_its_arguments() {
    let dir = scratch("analyzer-unscripted");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, b"")
        .install(&dir);
    let args = scip_args(&dir, WINDOWS);
    let ran = call(&installed, &args);
    assert_eq!(ran.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains(&format!("`rust-analyzer {}`", args.join(" "))),
        "{stderr}"
    );
    assert!(!dir.join(format!("{WINDOWS}.scip")).exists());
}

#[test]
fn a_call_other_than_scip_with_a_configuration_and_an_output_exits_2_and_names_its_arguments() {
    let dir = scratch("analyzer-other");
    let installed = AnalyzerScenario::default()
        .indexing(LINUX, b"")
        .install(&dir);
    let config = config(&dir, LINUX);
    for args in [
        vec!["--version"],
        vec!["scip", "/workspace", "--config-path", &config],
        vec![
            "scip",
            "/workspace",
            "--output",
            "x",
            "--config-path",
            &config,
        ],
        vec![
            "lsif",
            "/workspace",
            "--config-path",
            &config,
            "--output",
            "x",
        ],
    ] {
        let ran = call(&installed, &args);
        assert_eq!(ran.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert!(
            stderr.contains(&format!("`rust-analyzer {}`", args.join(" "))),
            "{stderr}"
        );
    }
    let bare = call(&installed, &["scip", "/workspace"]);
    assert_eq!(bare.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&bare.stderr);
    assert!(
        stderr.contains("`rust-analyzer scip /workspace`"),
        "{stderr}"
    );
}
