//! The Loft executable and version visible to agent hooks.
use loftspec_store::{StoreError, repository::GitCommand};
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The `loft` the hooks run: the first on the search path without the package runners'
/// directories, asked through git as git asks a merge driver's launcher.
pub fn inspect(root: &Path) -> (Option<PathBuf>, Result<Option<String>, StoreError>) {
    // A Git alias runs from the repository root. Resolve relative entries once
    // before either lookup, even when the caller is in a subdirectory.
    let path = hooks_path(&env::var_os("PATH").unwrap_or_default());
    let cwd = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    let path = env::join_paths(env::split_paths(&path).map(|p| cwd.join(p))).unwrap_or(path);
    let executable = locate(&path);
    (
        executable,
        GitCommand::on_search_path(path).launcher_version(root, "loft"),
    )
}

fn locate(path: &OsStr) -> Option<PathBuf> {
    for dir in env::split_paths(path) {
        // Git's shell and Windows can resolve different npm shims. Do not
        // attribute a shim's answer to a later binary on the search path.
        #[cfg(windows)]
        if ["loft", "loft.cmd", "loft.bat", "loft.com"]
            .iter()
            .any(|name| dir.join(name).is_file())
        {
            return None;
        }
        let candidate = dir.join(format!("loft{}", env::consts::EXE_SUFFIX));
        if executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn cargo_fallback() -> bool {
    env::var_os("CARGO_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".cargo")))
        .is_some_and(|p| {
            ["loft", "loft.exe"]
                .iter()
                .any(|name| executable(&p.join("bin").join(name)))
        })
}

fn executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if metadata.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    metadata.is_file()
}

/// `path` without any `node_modules/.bin` directory, where a package runner puts the project's
/// own `loft` and a host started outside the runner does not find it.
fn hooks_path(path: &OsStr) -> OsString {
    let kept = env::split_paths(path).filter(|dir| !dir.ends_with("node_modules/.bin"));
    env::join_paths(kept).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hooks_search_path_leaves_out_every_node_modules_bin() {
        let path = env::join_paths([
            "/project/node_modules/.bin",
            "/usr/local/bin",
            "/other/node_modules/.bin/",
            "/opt/.bin",
            "/usr/bin",
        ])
        .unwrap();
        let kept: Vec<_> = env::split_paths(&hooks_path(&path)).collect();
        assert_eq!(
            kept,
            ["/usr/local/bin", "/opt/.bin", "/usr/bin"].map(std::path::PathBuf::from)
        );
    }
}
