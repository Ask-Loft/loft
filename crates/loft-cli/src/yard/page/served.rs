//! The trees the page server serves, kept in `~/.yard/trees.json` so that a page server started
//! later serves them again. A command adds its tree before it gives the page's address, and the
//! page server reads them as it lists the trees.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use yardlog_store::git::YardGit;
use yardlog_store::home::{Home, HomeFile};

use crate::yard::failure::Failure;
use crate::yard::home_json::{self, strings};

/// What `~/.yard/trees.json` holds: the trees served.
#[derive(Default)]
struct Registry {
    trees: Vec<String>,
}

impl Registry {
    fn read(bytes: Option<&[u8]>) -> Self {
        let file = bytes
            .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            .unwrap_or(Value::Null);
        Self {
            trees: strings(&file["trees"]),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        home_json::bytes(&json!({ "trees": self.trees }))
    }
}

/// A tree registered: the top of its worktree as git names it, by its real path, and as the
/// request spelled it, where that spelling differs and can be told.
pub struct Registered {
    pub tree: PathBuf,
    pub spelled: Option<PathBuf>,
}

/// Adds the worktree that holds `dir` to the trees served, once; drops the trees that no longer
/// exist; gives its top, by its real path and as `dir` spells it.
pub fn register(
    home: &Home,
    dir: &Path,
    deadline: Option<std::time::Duration>,
) -> Result<Registered, Failure> {
    let real = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    let tree = YardGit::default().top_level(&real)?;
    add_before(home, &tree, deadline)?;
    // A link within the worktree that bears the name of what it links to would end the spelling
    // with the same names, so the spelling counts only where it leads to the top itself.
    let spelled = spelled_top(dir, &real, &tree)
        .filter(|spelled| *spelled != tree && canonical(spelled) == canonical(&tree));
    Ok(Registered { tree, spelled })
}

/// The top `tree` of the worktree that holds `dir`, as `dir` spells it: `dir` less the components
/// that lead from the top to it, where `dir` is absolute and ends with them; `real` is `dir`'s
/// real path.
fn spelled_top(dir: &Path, real: &Path, tree: &Path) -> Option<PathBuf> {
    let within = real.strip_prefix(tree).ok()?;
    if !dir.is_absolute() || !dir.ends_with(within) {
        return None;
    }
    dir.ancestors()
        .nth(within.components().count())
        .map(Path::to_path_buf)
}

/// Adds the top of a worktree, `tree`, to the trees served, once, as it is spelled, which is how
/// the page's address names it; drops as it does the trees that no longer exist, which every read
/// leaves out meanwhile. A tree already listed writes nothing and takes no lock, so a run that
/// may not write the home, as in a sandbox, still finds it served.
pub fn add(home: &Home, tree: &Path) -> Result<(), Failure> {
    add_before(home, tree, None)
}

fn add_before(
    home: &Home,
    tree: &Path,
    deadline: Option<std::time::Duration>,
) -> Result<(), Failure> {
    let shown = tree.display().to_string();
    if Registry::read(home.read(HomeFile::Trees)?.as_deref())
        .trees
        .contains(&shown)
    {
        return Ok(());
    }
    home_json::update(home, HomeFile::Trees, deadline, |bytes| {
        let mut registry = Registry::read(bytes.as_deref());
        let before = registry.bytes();
        registry.trees.retain(|tree| Path::new(tree).is_dir());
        if !registry.trees.contains(&shown) {
            registry.trees.push(shown.clone());
            registry.trees.sort();
        }
        let after = registry.bytes();
        (after != before).then_some(after)
    })?;
    Ok(())
}

/// The trees served that still exist. The file is read without its lock: it is only ever
/// replaced whole, by a rename, so a read sees one whole version of it.
pub fn trees(home: &Home) -> Result<Vec<PathBuf>, Failure> {
    let registry = Registry::read(home.read(HomeFile::Trees)?.as_deref());
    Ok(registry
        .trees
        .into_iter()
        .map(PathBuf::from)
        .filter(|tree| tree.is_dir())
        .collect())
}

/// Whether `tree` is one the page server serves. Each side is compared in its canonical form: a
/// tree is registered as git names its top, which on Windows is `C:/repo`, while a canonical path
/// there is written `\\?\C:\repo`, so the two never compare equal as written.
pub fn is_served(home: &Home, tree: &Path) -> Result<bool, Failure> {
    let tree = canonical(tree);
    Ok(trees(home)?.iter().any(|served| canonical(served) == tree))
}

/// `path` in its canonical form, or as written where it cannot be resolved.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    #[test]
    fn the_top_of_a_worktree_is_spelled_as_the_directory_registered_spells_it() {
        let spelled = |dir: &str, real: &str, tree: &str| {
            super::spelled_top(Path::new(dir), Path::new(real), Path::new(tree))
        };
        assert_eq!(
            spelled(
                "/tmp/w/crates/a",
                "/private/tmp/w/crates/a",
                "/private/tmp/w"
            ),
            Some(PathBuf::from("/tmp/w"))
        );
        assert_eq!(
            spelled("/tmp/w", "/private/tmp/w", "/private/tmp/w"),
            Some(PathBuf::from("/tmp/w"))
        );
        // A link inside the worktree leaves no spelling of its top to tell.
        assert_eq!(spelled("/w/link", "/w/crates/a", "/w"), None);
        assert_eq!(spelled("crates", "/w/crates", "/w"), None);
        assert_eq!(spelled("/elsewhere/x", "/w/x", "/other"), None);
    }
}
