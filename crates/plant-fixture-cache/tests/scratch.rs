//! A fresh directory for one test's cache, removed when it is dropped.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

pub struct Scratch(PathBuf);

impl Scratch {
    /// A directory named for the test `name`.
    pub fn new(name: &str) -> Self {
        let dir = env::temp_dir().join(format!("plant-fixture-cache-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
