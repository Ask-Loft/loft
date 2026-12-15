//! Whether an agent's working tree uses Loft (the Feature "Stay out of a repository that does not
//! use Loft"): where it, or a directory above it up to the top of its worktree, holds the
//! Format's manifest, its lock or a Yard Log of any branch; else where git's configuration sets
//! `loft.yard` to true. Yard Client's adapters ask it before anything else and do nothing where
//! the answer is no, so that the plugin can stay enabled in every repository.
//!
//! What a working tree holds is looked up on disk, with no git, so that a hook in a repository
//! that uses Loft pays for no process. The walk up ends at the directory that holds `.git`, a
//! directory in a repository and a file in a linked worktree or a submodule: what lies above the
//! top of the worktree belongs to another repository, or to none.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use yardlog::Agent;
use yardlog_store::git::YardGit;
use yardlog_store::home::{HOME_DIR, Home};

use crate::yard::working_tree;

/// The name in git's configuration that turns Yard Client on where nothing in the working tree
/// shows that it uses Loft.
pub const SETTING: &str = "loft.yard";

/// The entry that marks the top of a worktree.
const GIT: &str = ".git";

/// What shows that a working tree uses Loft, with the file or directory that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// The Format's manifest, `spec/loftspec.yaml`.
    Spec(PathBuf),
    /// The Format's lock, `loft.lock.json`.
    Lock(PathBuf),
    /// The `.yard/` directory that holds a Yard Log of any branch.
    YardLog(PathBuf),
    /// `loft.yard` set to true in git's configuration.
    Config,
}

impl Shown {
    /// The name `loft yard protocol` reports it by.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Spec(_) => "spec",
            Self::Lock(_) => "lock",
            Self::YardLog(_) => "yard-log",
            Self::Config => "config",
        }
    }
}

/// What shows that the working tree of `dir` uses Loft, where something does.
pub fn of_dir(dir: &Path) -> Option<Shown> {
    let dir = real(dir);
    held(&dir).or_else(|| configured(&dir))
}

/// What shows that the working tree of `agent`, whose hook runs in `dir`, uses Loft: `dir`'s
/// own, else that of the worktree its working stage lies in, else the setting.
pub fn of_agent(dir: &Path, agent: &Agent) -> Option<Shown> {
    let dir = real(dir);
    held(&dir)
        .or_else(|| followed(&dir, agent))
        .or_else(|| configured(&dir))
}

/// What shows that the working tree of `dir` uses Loft: as the command hooks decide it for
/// `agent`, where a caller is named, else for `dir` alone.
pub fn of(dir: &Path, agent: Option<&Agent>) -> Option<Shown> {
    agent.map_or_else(|| of_dir(dir), |agent| of_agent(dir, agent))
}

/// `dir` by its real path, as git and Yard Log's place name it, where it resolves.
fn real(dir: &Path) -> PathBuf {
    dir.canonicalize().unwrap_or_else(|_| dir.to_owned())
}

/// The report `loft yard protocol` gives of what `shown` shows.
pub fn report(shown: Option<&Shown>) -> Value {
    match shown {
        Some(shown) => json!({"usesLoft": true, "by": shown.name()}),
        None => json!({"usesLoft": false}),
    }
}

/// What `dir`, or a directory above it up to the top of its worktree, holds that shows Loft.
fn held(dir: &Path) -> Option<Shown> {
    let machine = machine_homes();
    for each in dir.ancestors() {
        let manifest = each
            .join(loftspec_store::fs::SPEC)
            .join(loftspec::paths::MANIFEST);
        if manifest.is_file() {
            return Some(Shown::Spec(manifest));
        }
        let lock = each.join(loftspec::change::publish::LOCK);
        if lock.is_file() {
            return Some(Shown::Lock(lock));
        }
        let yard = each.join(yardlog_store::YARD);
        if yard.is_dir()
            && !machine.contains(&yard)
            && yardlog_store::session::branches(each).is_ok_and(|branches| !branches.is_empty())
        {
            return Some(Shown::YardLog(yard));
        }
        if each.join(GIT).symlink_metadata().is_ok() {
            break;
        }
    }
    None
}

/// The machine's own directories, by their real paths, which hold no Yard Log and may hold many
/// directories: the one `LOFT_YARD_HOME` names, and the person's `~/.yard/` whatever it names.
fn machine_homes() -> Vec<PathBuf> {
    let person = std::env::home_dir()
        .filter(|home| home.is_absolute())
        .map(|home| home.join(HOME_DIR));
    Home::from_env()
        .map(|home| home.dir().to_owned())
        .into_iter()
        .chain(person)
        .map(|dir| real(&dir))
        .collect()
}

/// What the agent's working tree holds, where its working stage lies in a worktree other than
/// `dir`; asked only of a session that wrote Yard Log in one.
fn followed(dir: &Path, agent: &Agent) -> Option<Shown> {
    let home = Home::from_env()?;
    let working = working_tree::resolve(Some(&home), agent, dir).ok()?;
    if working == dir {
        return None;
    }
    held(&working)
}

/// Whether git's configuration, from `dir`, sets `loft.yard` to a value git reads as true; a
/// value git reads as no boolean turns nothing on.
fn configured(dir: &Path) -> Option<Shown> {
    matches!(YardGit::default().flag(dir, SETTING), Ok(Some(true))).then_some(Shown::Config)
}
