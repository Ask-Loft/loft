//! Whether connected mode is on for a tree, where its versions go, and what keeps it off (the
//! Feature "Turn connected mode on"). `LOFT_YARD_SERVER_ENDPOINT` and `LOFT_YARD_SERVER_TOKEN`
//! both set turn it on for the address they name. With neither set, `loft.yardServer` true in
//! git's configuration turns it on for the Yard Server that the kept sign-in to the remote of the
//! tree's manifest covers. It makes no request, refreshes no token and writes nothing.

use std::path::{Path, PathBuf};

use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::outbox::Outbox;

use crate::connect::remote::signins::{self, Uncovered};
use crate::machine::environment;
use crate::tree::manifest::{self, Unread};

/// The variable that names Yard Server's base address.
pub const ENDPOINT: &str = "LOFT_YARD_SERVER_ENDPOINT";

/// The variable that names the token Yard Server admits the person by.
pub const TOKEN: &str = "LOFT_YARD_SERVER_TOKEN";

/// The name in git's configuration that turns connected mode on through a kept sign-in.
const SETTING: &str = "loft.yardServer";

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
    /// No sign-in to the remote at this address is kept.
    NoSignIn(String),
    /// The sign-in to the remote at this address covers no Yard Server.
    NoYardServer(String),
}

/// The address and the token that the two variables name.
///
/// # Errors
///
/// A variable is unset or empty: each that is.
pub(super) fn variables() -> Result<(String, String), Vec<&'static str>> {
    match (environment::text(ENDPOINT), environment::text(TOKEN)) {
        (Some(endpoint), Some(token)) => Ok((endpoint, token)),
        (endpoint, token) => Err([(ENDPOINT, endpoint), (TOKEN, token)]
            .into_iter()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name)
            .collect()),
    }
}

/// The outbox a write of the Yard Log of `tree` copies its versions into, where connected mode is
/// on for the tree.
pub fn outbox(tree: &Path) -> Option<Outbox> {
    match of(tree) {
        Mode::On(outbox) => Some(outbox),
        Mode::Off(_) => None,
    }
}

/// Whether connected mode is on for `tree`, the top of a worktree.
pub fn of(tree: &Path) -> Mode {
    let endpoint = match variables() {
        Ok((endpoint, _)) => Ok(endpoint),
        Err(missing) => match missing[..] {
            [one] => Err(Reason::Missing(one)),
            _ => signed_in(&YardGit::default(), tree, signins::file().ok().as_deref()),
        },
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
