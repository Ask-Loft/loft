//! The indexing port, the only module of the check that runs a program: the `rust-analyzer` that
//! the search path finds, run over a workspace once for each platform its code is compiled for to
//! write its SCIP indexes in a directory of the run's own, and the indexes read back. The check's
//! tests put the Software Plant's rust-analyzer simulator first on that search path.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::thread;
use std::time::Duration;

use protobuf::Message;
use scip::types::Index;

/// The targets rust-analyzer indexes the workspace for, one for each platform its code is
/// compiled for: Linux, Windows and macOS. Code under a `cfg` of one platform alone is in that
/// platform's index only.
pub const PLATFORMS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
];

/// What names the install of rust-analyzer when it cannot run.
const INSTALL: &str = "run `rustup component add rust-analyzer`";

/// The SCIP indexes rust-analyzer writes of the workspace at `root`, one for each of
/// [`PLATFORMS`], run in parallel with their files in a directory of this run's own in `out`,
/// which is removed before they are returned.
///
/// # Errors
///
/// `out` cannot be written, rust-analyzer is missing or fails, naming its install, or an index
/// cannot be read.
pub fn indexes_of(root: &Path, out: &Path) -> Result<Vec<Index>, String> {
    let run = RunDirectory::claim(out)?;
    let dir = run.0.as_path();
    thread::scope(|scope| {
        let runs: Vec<_> = PLATFORMS
            .iter()
            .map(|target| scope.spawn(move || index_for(root, target, dir)))
            .collect();
        runs.into_iter()
            .map(|run| {
                run.join()
                    .unwrap_or_else(|_| Err("an index's reading panicked".to_owned()))
            })
            .collect()
    })
}

/// The call of rust-analyzer that writes the SCIP index of the workspace at `root` for `target`:
/// the command, `rust-analyzer scip` with a configuration that names `target` and that this
/// writes in `dir`, and the path in `dir` of the index the command writes.
///
/// # Errors
///
/// The configuration cannot be written.
pub fn scip(root: &Path, target: &str, dir: &Path) -> Result<(Command, PathBuf), String> {
    let config = dir.join(format!("{target}.json"));
    fs::write(&config, format!(r#"{{"cargo":{{"target":"{target}"}}}}"#))
        .map_err(|error| format!("{} cannot be written: {error}", config.display()))?;
    let file = dir.join(format!("{target}.scip"));
    let mut command = Command::new("rust-analyzer");
    command
        .arg("scip")
        .arg(root)
        .arg("--config-path")
        .arg(&config)
        .arg("--output")
        .arg(&file);
    Ok((command, file))
}

/// The SCIP index rust-analyzer writes of the workspace at `root` for `target`, with its
/// configuration and its index in `dir`.
fn index_for(root: &Path, target: &str, dir: &Path) -> Result<Index, String> {
    let (mut command, file) = scip(root, target, dir)?;
    let ran = command
        .output()
        .map_err(|error| format!("rust-analyzer cannot run ({error}); {INSTALL}"))?;
    if !ran.status.success() {
        return Err(format!(
            "rust-analyzer could not index the workspace for {target}; if it is missing, \
             {INSTALL}:\n{}",
            String::from_utf8_lossy(&ran.stderr).trim_end()
        ));
    }
    let bytes = fs::read(&file)
        .map_err(|error| format!("rust-analyzer wrote no index for {target} ({error})"))?;
    let index = Index::parse_from_bytes(&bytes)
        .map_err(|error| format!("the index for {target} cannot be read: {error}"))?;
    if index.documents.is_empty() {
        return Err(format!(
            "the index for {target} holds no document: rust-analyzer loaded no project of the \
             workspace"
        ));
    }
    Ok(index)
}

/// How long ago an entry of the indexes' directory was last changed when no run uses it any
/// more: no run lasts a day.
const STALE: Duration = Duration::from_hours(24);

/// A directory of one run's own, removed with what it holds when it is dropped.
struct RunDirectory(PathBuf);

impl RunDirectory {
    /// A new directory in `out`, named after the process and the first number that names no
    /// directory there yet, once each entry of `out` older than [`STALE`] is removed. Making a
    /// directory fails where one exists, so no two runs, in one process or in two, ever share one.
    fn claim(out: &Path) -> Result<Self, String> {
        fs::create_dir_all(out)
            .map_err(|error| format!("{} cannot be made: {error}", out.display()))?;
        sweep(out);
        let mut number = 0_u32;
        loop {
            let dir = out.join(format!("{}-{number}", process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(format!("{} cannot be made: {error}", dir.display())),
            }
        }
    }
}

impl Drop for RunDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes each entry of `out` last changed more than [`STALE`] ago: the directory of a run
/// stopped before it could remove it, and the files the check wrote there before each run had a
/// directory of its own. An entry that cannot be read or removed is left.
fn sweep(out: &Path) {
    let Ok(entries) = fs::read_dir(out) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let stale = metadata
            .modified()
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > STALE);
        if !stale {
            continue;
        }
        let path = entry.path();
        let _ = if metadata.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
    }
}
