//! A scratch directory of one test's own.

use std::env;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process;

/// A fresh directory for one test, removed with what it holds when it is dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// A fresh directory for the test `name`, named after it and the process, so that no two
    /// tests share one, in one process or in two.
    pub fn new(name: &str) -> Self {
        let dir = env::temp_dir().join(format!("plant-unused-exports-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
