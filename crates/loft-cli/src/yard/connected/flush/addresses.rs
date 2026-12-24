//! The addresses a flush sends to, each with what it is sent with: the one that the two variables
//! name with their token, or, with neither set, each Yard Server that a kept sign-in covers (the
//! "Send with the person's sign-in" Feature), with the sign-ins that give a token for it. It asks
//! neither the repository nor its settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use yardlog_store::outbox;

use super::limits::Limits;
use super::settle::Failed;
use crate::connect::remote::signins::{self, Companion};
use crate::connect::remote::{Remedy, RemoteError};
use crate::escaped::Escaped;
use crate::yard::connected::mode::{self, Variables};

/// The address of a Yard Server, without a trailing `/`, and what a flush is admitted there by.
pub(super) struct Address {
    pub endpoint: String,
    pub credential: Credential,
}

/// What gives the token for an address.
pub(super) enum Credential {
    /// The token `LOFT_YARD_SERVER_TOKEN` names.
    Token(String),
    /// The sign-ins of `file` that cover the address, in the order of their remotes' addresses.
    SignIns {
        file: PathBuf,
        covering: Vec<Companion>,
    },
}

impl Credential {
    /// The token to send with, and the sign-in that gave it, where one did: of the sign-ins, the
    /// first to give one, each refresh waiting for its answer as a batch does. After one that gave
    /// none, the next is asked only while the run has time.
    ///
    /// # Errors
    ///
    /// No sign-in gave one: why each asked did not, with their clients where every sign-in was
    /// asked and refused, so that only a new one mends it.
    pub(super) fn token(
        &self,
        limits: &Limits<'_>,
    ) -> Result<(String, Option<&Companion>), Failed> {
        let (file, covering) = match self {
            Self::Token(token) => return Ok((token.clone(), None)),
            Self::SignIns { file, covering } => (file, covering),
        };
        let mut errors: Vec<RemoteError> = Vec::new();
        for sign_in in covering {
            if !errors.is_empty() && !limits.has_time() {
                break;
            }
            let (remote, resource) = (&sign_in.remote, &sign_in.resource);
            match signins::access_token(file, remote, Some(resource), limits.wait()) {
                Ok(token) => return Ok((token, Some(sign_in))),
                Err(error) => errors.push(error),
            }
        }
        let all_refused =
            errors.len() == covering.len() && errors.iter().all(RemoteError::refuses_sign_in);
        let refused = covering.iter().filter(|_| all_refused);
        let refused = refused.map(|sign_in| sign_in.client.clone()).collect();
        let whys: Vec<String> = errors.iter().map(said).collect();
        Err(Failed::sign_in(whys.join("; "), refused))
    }
}

/// Why a sign-in gave no token. Of an authorization server that gave no answer to go by, it says
/// that and no more: signing in again would mend nothing.
fn said(error: &RemoteError) -> String {
    match error {
        RemoteError::Unreachable { address, reason } => format!(
            "the authorization server did not answer at {} with a token: {}",
            Escaped(address),
            Escaped(reason)
        ),
        error => error
            .said(Remedy::Kept)
            .unwrap_or_else(|| error.to_string()),
    }
}

/// Every address there is a token for, in the order of the addresses: none with one of the two
/// variables alone.
pub(super) fn given() -> Vec<Address> {
    match mode::variables() {
        Variables::Both { endpoint, token } => vec![Address {
            endpoint: outbox::bare(&endpoint).to_owned(),
            credential: Credential::Token(token),
        }],
        Variables::Missing(_) => Vec::new(),
        Variables::Neither => signed_in(),
    }
}

/// Every address that the two variables or a kept sign-in give a token for, whichever of them the
/// flush of this process sends to: the flush of a session without the variables sends to the
/// others. It asks for no token.
pub(in crate::yard::connected) fn sendable() -> BTreeSet<String> {
    let covered = signed_in().into_iter().map(|address| address.endpoint);
    let mut sendable: BTreeSet<String> = covered.collect();
    if let Variables::Both { endpoint, .. } = mode::variables() {
        sendable.insert(outbox::bare(&endpoint).to_owned());
    }
    sendable
}

/// The Yard Servers that the person's kept sign-ins cover.
fn signed_in() -> Vec<Address> {
    let Ok(file) = signins::file() else {
        return Vec::new();
    };
    covering(&file)
        .into_iter()
        .map(|(endpoint, covering)| Address {
            endpoint,
            credential: Credential::SignIns {
                file: file.clone(),
                covering,
            },
        })
        .collect()
}

/// The sign-ins of `file` that cover each Yard Server, by its address, each address's in the order
/// of their remotes' addresses.
pub(super) fn covering(file: &Path) -> BTreeMap<String, Vec<Companion>> {
    let mut by_endpoint: BTreeMap<String, Vec<Companion>> = BTreeMap::new();
    for companion in signins::companions(file, mode::KIND) {
        let endpoint = outbox::bare(&companion.resource).to_owned();
        by_endpoint.entry(endpoint).or_default().push(companion);
    }
    by_endpoint
}

#[cfg(test)]
mod tests {
    use super::said;
    use crate::connect::remote::RemoteError;
    use crate::escaped::{ESCAPED, HOSTILE, shown};

    #[test]
    fn what_a_server_that_gave_no_token_said_is_written_escaped() {
        let (address, reason) = (HOSTILE.to_owned(), HOSTILE.to_owned());
        let why = said(&RemoteError::Unreachable { address, reason });
        assert!(shown(&why), "{why:?}");
        assert_eq!(why.matches(ESCAPED).count(), 2, "{why}");
    }
}
