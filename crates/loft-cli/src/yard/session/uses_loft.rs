//! Whether Yard Client acts for an agent. It does where the agent's working tree uses Loft (the
//! Feature "Stay out of a repository that does not use Loft"): where it, or a directory above it
//! up to the top of its worktree, holds the Format's manifest, its lock or a Yard Log of any
//! branch; else where git's configuration sets `loft.yard` to true. And where `loft.yard` is
//! `request`, it waits until the session asks (the Feature "Wait until a session asks for Yard").
//! Yard Client's adapters ask it before anything else and do nothing where the answer is no, so
//! that the plugin can stay enabled in every repository.
//!
//! What a working tree holds is looked up on disk, with no git. The walk up ends at the directory
//! that holds `.git`, a directory in a repository and a file in a linked worktree or a submodule:
//! what lies above the top of the worktree belongs to another repository, or to none.

use std::cell::LazyCell;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use yardlog::Agent;
use yardlog_store::git::YardGit;
use yardlog_store::home::{HOME_DIR, Home};

use super::request;
use crate::yard::working_tree;

/// The name in git's configuration that turns Yard Client on where nothing in the working tree
/// shows that it uses Loft, or makes it wait to be asked.
pub const SETTING: &str = "loft.yard";

/// The value of [`SETTING`] that makes Yard Client wait until a session asks for it.
const ON_REQUEST: &str = "request";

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
    /// `loft.yard` set to true, or to `request`, in git's configuration.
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

/// What Yard Client does for an agent, with what shows that its working tree uses Loft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acts {
    /// Nothing: the working tree does not use Loft.
    Off,
    /// It waits until the session asks for Yard.
    Waits(Shown),
    /// It serves the agent.
    On(Shown),
}

impl Acts {
    /// The report `loft yard protocol` gives of it.
    pub fn report(&self) -> Value {
        match self {
            Self::Off => json!({"usesLoft": false}),
            Self::Waits(shown) => {
                json!({"usesLoft": true, "by": shown.name(), "onRequest": true})
            }
            Self::On(shown) => json!({"usesLoft": true, "by": shown.name()}),
        }
    }
}

/// What Yard Client does in the working tree of `dir`: as the command hooks decide it for
/// `agent`, where a caller is named, else for `dir` alone.
///
/// Where `loft.yard` is `request`, it waits, unless the agent's session asked for Yard or wrote
/// Yard Log, which `~/.yard/` tells without git, or the branch holds an Assembly under way. Else
/// what shows that the working tree uses Loft is `dir`'s own, then that of the worktree the
/// agent's working stage lies in, then the setting.
pub fn of(dir: &Path, agent: Option<&Agent>) -> Acts {
    let dir = real(dir);
    // Git is asked once, and only where the answer decides something.
    let set = LazyCell::new(|| setting(&dir));
    if !agent.is_some_and(request::chose)
        && set.as_deref() == Some(ON_REQUEST)
        && !request::assembly_under_way(&dir)
    {
        return Acts::Waits(held(&dir).unwrap_or(Shown::Config));
    }
    held(&dir)
        .or_else(|| agent.and_then(|agent| followed(&dir, agent)))
        .or_else(|| configured(&dir, set.as_deref()))
        .map_or(Acts::Off, Acts::On)
}

/// `dir` by its real path, as git and Yard Log's place name it, where it resolves.
fn real(dir: &Path) -> PathBuf {
    dir.canonicalize().unwrap_or_else(|_| dir.to_owned())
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

/// The value git's configuration gives `loft.yard` from `dir`; none where it is unset or git
/// cannot tell.
fn setting(dir: &Path) -> Option<String> {
    YardGit::default().value(dir, SETTING).ok().flatten()
}

/// Whether `value`, which git's configuration gives `loft.yard` from `dir`, turns Yard Client on:
/// `request`, or a value git reads as true. A value git reads as no boolean turns nothing on, and
/// git is asked how it reads one only where there is one.
fn configured(dir: &Path, value: Option<&str>) -> Option<Shown> {
    let value = value?;
    let is_on =
        value == ON_REQUEST || matches!(YardGit::default().flag(dir, SETTING), Ok(Some(true)));
    is_on.then_some(Shown::Config)
}
