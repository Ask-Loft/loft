//! rust-analyzer, run over a workspace to write its SCIP index, and the index read back.

use std::env;
use std::fs;
use std::path::Path;
use std::process::{self, Command};

use protobuf::Message;
use scip::types::Index;

/// What names the install of rust-analyzer when it cannot run.
const INSTALL: &str = "run `rustup component add rust-analyzer`";

/// The SCIP index rust-analyzer writes of the workspace at `root`.
///
/// # Errors
///
/// rust-analyzer is missing or fails, naming its install, or its index cannot be read.
pub fn index_of(root: &Path) -> Result<Index, String> {
    let out = env::temp_dir().join(format!("unused-exports-{}.scip", process::id()));
    let ran = Command::new("rust-analyzer")
        .arg("scip")
        .arg(root)
        .arg("--output")
        .arg(&out)
        .output()
        .map_err(|error| format!("rust-analyzer cannot run ({error}); {INSTALL}"))?;
    if !ran.status.success() {
        let _ = fs::remove_file(&out);
        return Err(format!(
            "rust-analyzer could not index the workspace; if it is missing, {INSTALL}:\n{}",
            String::from_utf8_lossy(&ran.stderr).trim_end()
        ));
    }
    let bytes =
        fs::read(&out).map_err(|error| format!("{} cannot be read: {error}", out.display()));
    let _ = fs::remove_file(&out);
    Index::parse_from_bytes(&bytes?).map_err(|error| format!("the index cannot be read: {error}"))
}
