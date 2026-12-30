//! Whether connected mode is on for a tree, where its versions go, and what keeps it off (the
//! Feature "Turn connected mode on"). `LOFT_YARD_SERVER_ENDPOINT` and `LOFT_YARD_SERVER_TOKEN`
//! both set turn it on for the address they name. With neither set, `loft.yardServer` true in
//! git's configuration turns it on for the Yard Server that the kept sign-in to the remote of the
//! tree's manifest covers. It makes no request, refreshes no token and writes nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::outbox::Outbox;

use crate::connect::remote::signins::{self, Uncovered};
use crate::connect::remote::without_user;
use crate::escaped::Escaped;
use crate::machine::environment;
use crate::tree::manifest::{self, Unread};

/// The variable that names Yard Server's base address.
pub const ENDPOINT: &str = "LOFT_YARD_SERVER_ENDPOINT";

/// The variable that names the token Yard Server admits the person by.
pub const TOKEN: &str = "LOFT_YARD_SERVER_TOKEN";

/// The name in git's configuration that turns connected mode on through a kept sign-in.
pub(super) const SETTING: &str = "loft.yardServer";

/// The kind of the companion resource that is a Yard Server.
pub(super) const KIND: &str = "yard";

/// Whether connected mode is on for a tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    /// On: the outbox of the address its versions go to.
    On(Outbox),
    Off(Reason),
}

/// What keeps connected mode off for a tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Reason {
    /// Nobody turned it on: neither variable is set, and `loft.yardServer` is unset or false, or
    /// git cannot say.
    Unasked,
    /// One of the two variables is set, and this one is unset or empty.
    Missing(&'static str),
    /// It is turned on, and no home directory is known to keep the outbox in.
    Homeless,
    /// Git reads the value of `loft.yardServer` as no boolean.
    NotBoolean,
    /// The tree holds no `spec/loftspec.yaml`.
    NoManifest,
    /// The tree's `spec/loftspec.yaml` does not read.
    UnreadManifest,
    /// The tree's manifest names no remote.
    NoRemote,
    /// The kept sign-ins, in this file, do not read.
    UnreadSignIns(PathBuf),
    /// No sign-in to the remote at this address is kept, or the one kept cannot be used.
    NoSignIn(String),
    /// The sign-in to the remote at this address covers no Yard Server.
    NoYardServer(String),
}

impl Reason {
    /// The reason in words, with what mends it where a command does; none where nobody turned
    /// connected mode on. The manifest's remote is whatever the manifest holds, so it is named as
    /// an error of a remote names it: without its user information, and escaped.
    pub fn said(&self) -> Option<String> {
        let shown = |address: &str| Escaped(&without_user(address)).to_string();
        Some(match self {
            Self::Unasked => return None,
            Self::Missing(variable) => format!("{variable} is unset or empty"),
            Self::Homeless => "no home directory is known".to_owned(),
            Self::NotBoolean => format!("git reads the value of `{SETTING}` as no boolean"),
            Self::NoManifest => "there is no spec/loftspec.yaml to name a remote".to_owned(),
            Self::UnreadManifest => "spec/loftspec.yaml does not read".to_owned(),
            Self::NoRemote => "spec/loftspec.yaml names no remote: `loft remote set <address>` \
                               names one"
                .to_owned(),
            Self::UnreadSignIns(file) => {
                format!("the kept sign-ins in {} do not read", file.display())
            }
            Self::NoSignIn(address) => format!(
                "no usable sign-in to {} is kept: `loft remote login` signs in to it",
                shown(address)
            ),
            Self::NoYardServer(address) => format!(
                "the sign-in to {} covers no Yard Server: `loft remote login` signs in again",
                shown(address)
            ),
        })
    }
}

/// What the two variables name. One that is empty counts as unset.
pub(super) enum Variables {
    Both {
        endpoint: String,
        token: String,
    },
    /// One is set, and this one is not.
    Missing(&'static str),
    Neither,
}

impl Variables {
    /// The names of those that are not set.
    pub fn missing(&self) -> Vec<&'static str> {
        match self {
            Self::Both { .. } => Vec::new(),
            Self::Missing(name) => vec![name],
            Self::Neither => vec![ENDPOINT, TOKEN],
        }
    }
}

/// Whether this process goes without the two variables, as the page server does.
static WITHOUT_VARIABLES: AtomicBool = AtomicBool::new(false);

/// Makes this process read the two variables as unset from now on. The page server serves every
/// tree of the machine, while the variables are those of the one session or command that started
/// it, so a write it makes goes by the setting and the sign-in of its own tree.
pub fn go_without_variables() {
    WITHOUT_VARIABLES.store(true, Ordering::Relaxed);
}

pub(super) fn variables() -> Variables {
    if WITHOUT_VARIABLES.load(Ordering::Relaxed) {
        return Variables::Neither;
    }
    match (environment::text(ENDPOINT), environment::text(TOKEN)) {
        (Some(endpoint), Some(token)) => Variables::Both { endpoint, token },
        (Some(_), None) => Variables::Missing(TOKEN),
        (None, Some(_)) => Variables::Missing(ENDPOINT),
        (None, None) => Variables::Neither,
    }
}

/// The outbox a write of the Yard Log of `tree` copies its versions into, where connected mode is
/// on for the tree.
pub fn outbox(tree: &Path) -> Option<Outbox> {
    let endpoint = match variables() {
        Variables::Both { endpoint, .. } => endpoint,
        Variables::Missing(_) => return None,
        Variables::Neither => covered(&YardGit::default(), tree, signins::file().ok().as_deref())?,
    };
    Some(Home::from_env()?.outbox(&endpoint))
}

/// The address [`signed_in`] gives, for a write, which needs no reason where there is none: git,
/// a process for each write, is asked only where a sign-in kept in `file` covers a Yard Server.
fn covered(git: &YardGit, tree: &Path, file: Option<&Path>) -> Option<String> {
    let file = file.filter(|file| !signins::companions(file, KIND).is_empty())?;
    signed_in(git, tree, Some(file)).ok()
}

/// Whether connected mode is on for the tree that holds `dir`. Where git finds no repository there,
/// or cannot be run, the two variables decide alone.
pub fn here(dir: &Path) -> Mode {
    of(YardGit::default().top_level(dir).ok().as_deref())
}

/// Whether connected mode is on for `tree`, the top of a worktree, or by the two variables alone
/// where there is none.
pub(super) fn of(tree: Option<&Path>) -> Mode {
    let endpoint = match variables() {
        Variables::Both { endpoint, .. } => Ok(endpoint),
        Variables::Missing(name) => Err(Reason::Missing(name)),
        Variables::Neither => tree
            .ok_or(Reason::Unasked)
            .and_then(|tree| signed_in(&YardGit::default(), tree, signins::file().ok().as_deref())),
    };
    match (endpoint, Home::from_env()) {
        (Ok(endpoint), Some(home)) => Mode::On(home.outbox(&endpoint)),
        (Ok(_), None) => Mode::Off(Reason::Homeless),
        (Err(reason), _) => Mode::Off(reason),
    }
}

/// The address of the Yard Server that the sign-in kept in `file` for the remote of `tree`'s
/// manifest covers, where git's configuration turns connected mode on for the tree.
fn signed_in(git: &YardGit, tree: &Path, file: Option<&Path>) -> Result<String, Reason> {
    turned_on(git, tree)?;
    let address = manifest::member(tree, "remote")
        .map_err(|unread| match unread {
            Unread::Absent => Reason::NoManifest,
            Unread::Damaged => Reason::UnreadManifest,
        })?
        .ok_or(Reason::NoRemote)?;
    let file = file.ok_or(Reason::Homeless)?;
    signins::companion(file, &address, KIND).map_err(|uncovered| match uncovered {
        Uncovered::Unreadable => Reason::UnreadSignIns(file.to_owned()),
        Uncovered::NoSignIn => Reason::NoSignIn(address),
        Uncovered::NotListed => Reason::NoYardServer(address),
    })
}

/// Whether git's configuration sets [`SETTING`] to true for `tree`; the reason it does not. Git
/// fails alike on a value that is no boolean and on anything else, so where it fails, the value is
/// asked for as it is written: only one that is there is no boolean.
fn turned_on(git: &YardGit, tree: &Path) -> Result<(), Reason> {
    match git.flag(tree, SETTING) {
        Ok(Some(true)) => Ok(()),
        Ok(_) => Err(Reason::Unasked),
        Err(_) => match git.value(tree, SETTING) {
            Ok(Some(_)) => Err(Reason::NotBoolean),
            _ => Err(Reason::Unasked),
        },
    }
}

#[cfg(test)]
mod tests;
