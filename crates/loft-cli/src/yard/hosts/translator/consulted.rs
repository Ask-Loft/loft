//! What a tool call consults, for its `tool.start` (the Feature "Classify what a tool call
//! consults"): the `loft` subcommands and the classes of what its shell commands read, and the
//! classes of the files it edits. Only the names and the classes leave here, never a command or
//! a patch.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value, json};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;

use super::observation::Work;
use crate::yard::page::served;
use crate::yard::session::consult::{
    Class, Target, class_in, class_of, loft_names, ordered, read_paths, shell_work,
};
use crate::yard::working_tree::{containing, real};

/// The trees a path may lie in, as [`look_up`] finds them, asked once for each directory by a
/// process: a hook's process lasts one hook, or one batch of observations, so what it serves does
/// not change under it.
fn known_trees(dir: &str) -> Vec<String> {
    static KNOWN: Mutex<BTreeMap<String, Vec<String>>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known
        .entry(dir.to_owned())
        .or_insert_with(|| look_up(dir))
        .clone()
}

/// The trees a path may lie in: those the page server serves, and the worktree that holds the
/// hook's directory, which may lie within one of them, as a linked worktree may.
fn look_up(dir: &str) -> Vec<String> {
    let mut known = served_trees();
    if let Ok(top) = YardGit::default().top_level(Path::new(dir)) {
        known.push(top.display().to_string());
    }
    known
}

/// The class of `path`, named from the directory `dir`, among the known `trees`, which go by their
/// real paths: that of the file it reaches through any link on its way, as a session whose
/// directory is a link names its tree's files, else that of its own words, as of a link to a file
/// that no known tree holds.
fn class(path: &str, dir: &str, trees: &[String]) -> Class {
    if path.starts_with('~') {
        return class_of(path, dir, trees);
    }
    let reached = real(&Path::new(dir).join(path)).display().to_string();
    class_in(&reached, dir, trees).unwrap_or_else(|| class_of(path, dir, trees))
}

fn served_trees() -> Vec<String> {
    Home::from_env()
        .and_then(|home| served::trees(&home).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|tree| tree.display().to_string())
        .collect()
}

// An unresolved final link can create a file outside the tree.
fn destination(named: &Path) -> Option<std::path::PathBuf> {
    if named.is_symlink() {
        named.canonicalize().ok()
    } else {
        Some(real(named))
    }
}

fn names(classes: &[Class]) -> Value {
    json!(classes.iter().map(|class| class.name()).collect::<Vec<_>>())
}

/// The fields a tool call's `tool.start` gains for what its `work` consults, in a session that
/// works in the real directory `dir`, what it reads only where the events tell it (`reads`). The
/// known trees are looked up only where there is a path to class. Worked out before the session's
/// lock is taken, since it may ask git for the worktree.
pub fn fields(work: &Work, dir: &str, reads: bool) -> Map<String, Value> {
    let loft = loft_names(work.commands());
    let mut read = Vec::new();
    if reads {
        read = read_paths(work.commands(), work.runs_from(dir));
        read.extend(work.reads());
    }
    let edit = work.edit();
    let trees = if read.is_empty() && edit.is_none() {
        Vec::new()
    } else {
        known_trees(dir)
    };
    let reads = ordered(read.iter().map(|(path, from)| class(path, from, &trees)));
    let edits = ordered(edit.into_iter().flat_map(|edit| {
        let classes = edit.paths.iter();
        classes.map(|path| class(path, &edit.from, &trees))
    }));
    let mut fields = Map::new();
    if work.edit().is_none() && work.command_line().is_some() {
        // Only a possible direct write needs the worktree boundary.
        let roots = std::cell::LazyCell::new(|| {
            let at = Path::new(dir);
            [containing(at).unwrap_or(at).display().to_string()]
        });
        let served = std::cell::LazyCell::new(served_trees);
        let inside = |path: &str, from: &str| {
            let roots = &*roots;
            let named = Path::new(from).join(path);
            if named
                .components()
                .any(|part| matches!(part.as_os_str().to_str(), Some(".git" | ".yard")))
            {
                return Target::Outside;
            }
            let Some(reached) = destination(&named) else {
                return Target::Outside;
            };
            let target = reached.to_string_lossy();
            if class_of(&target, dir, roots) != Class::Other
                && containing(&reached).is_none_or(|tree| tree == Path::new(&roots[0]))
            {
                Target::Local
            } else if class_of(&target, dir, &served) != Class::Other {
                Target::Served
            } else {
                Target::Outside
            }
        };
        if let Some(kind) = shell_work(work.commands(), work.runs_from(dir), inside) {
            fields.insert("shellWork".to_owned(), json!(kind));
        }
    }
    for (name, value, empty) in [
        ("loft", json!(loft), loft.is_empty()),
        ("reads", names(&reads), reads.is_empty()),
        ("edits", names(&edits), edits.is_empty()),
    ] {
        if !empty {
            fields.insert(name.to_owned(), value);
        }
    }
    fields
}
