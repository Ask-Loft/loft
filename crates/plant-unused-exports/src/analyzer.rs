//! rust-analyzer, run over a workspace once for each platform its code is compiled for to write
//! its SCIP indexes, and the indexes read back.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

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
/// [`PLATFORMS`], run in parallel with their files in the directory `out`.
///
/// # Errors
///
/// `out` cannot be written, rust-analyzer is missing or fails, naming its install, or an index
/// cannot be read.
pub fn indexes_of(root: &Path, out: &Path) -> Result<Vec<Index>, String> {
    fs::create_dir_all(out)
        .map_err(|error| format!("{} cannot be made: {error}", out.display()))?;
    thread::scope(|scope| {
        let runs: Vec<_> = PLATFORMS
            .iter()
            .map(|target| scope.spawn(move || index_for(root, target, out)))
            .collect();
        runs.into_iter()
            .map(|run| {
                run.join()
                    .unwrap_or_else(|_| Err("an index's reading panicked".to_owned()))
            })
            .collect()
    })
}

/// The SCIP index rust-analyzer writes of the workspace at `root` for `target`, with its
/// configuration and its index in `out`.
fn index_for(root: &Path, target: &str, out: &Path) -> Result<Index, String> {
    let config = out.join(format!("{target}.json"));
    fs::write(&config, format!(r#"{{"cargo":{{"target":"{target}"}}}}"#))
        .map_err(|error| format!("{} cannot be written: {error}", config.display()))?;
    let file = out.join(format!("{target}.scip"));
    let ran = Command::new("rust-analyzer")
        .arg("scip")
        .arg(root)
        .arg("--config-path")
        .arg(&config)
        .arg("--output")
        .arg(&file)
        .output()
        .map_err(|error| format!("rust-analyzer cannot run ({error}); {INSTALL}"))?;
    if !ran.status.success() {
        return Err(format!(
            "rust-analyzer could not index the workspace for {target}; if it is missing, \
             {INSTALL}:\n{}",
            String::from_utf8_lossy(&ran.stderr).trim_end()
        ));
    }
    let bytes =
        fs::read(&file).map_err(|error| format!("{} cannot be read: {error}", file.display()))?;
    Index::parse_from_bytes(&bytes)
        .map_err(|error| format!("the index for {target} cannot be read: {error}"))
}
