//! What the skill's tests share: its source, its Markdown as they read it, and its text as an
//! agent comes to read it.

pub mod disclosure;
pub mod markdown;
#[cfg(unix)]
pub mod operations;

use std::path::{Path, PathBuf};

/// The source of the `loft-spec` skill.
pub fn skill_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skill/loft-spec")
}
