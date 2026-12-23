//! The addresses a flush sends to, each with what it is sent with: the one that the two variables
//! name with their token, or, with neither set, each Yard Server that a kept sign-in covers (the
//! "Send with the person's sign-in" Feature), with the sign-ins that give a token for it. It asks
//! neither the repository nor its settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::limits::Limits;
use crate::connect::remote::signins::{self, Companion};
use crate::connect::remote::{Remedy, RemoteError};
use crate::escaped::Escaped;
use crate::yard::connected::mode;

/// The address of a Yard Server, without a trailing `/`, and what a flush is admitted there by.
pub(in crate::yard) struct Address {
    pub endpoint: String,
    pub credential: Credential,
}

/// What gives the token for an address.
pub(in crate::yard) enum Credential {
    /// The token `LOFT_YARD_SERVER_TOKEN` names.
    Token(String),
    /// The sign-ins of `file` that cover the address, in the order of their remotes' addresses.
    SignIns {
        file: PathBuf,
        covering: Vec<Companion>,
    },
}

impl Credential {
    /// The token to send with: of the sign-ins, that of the first to give one, each refresh
    /// waiting for its answer as a batch does. After one that gave none, the next is asked only
    /// while the run has time.
    ///
    /// # Errors
    ///
    /// No sign-in gave one: why each asked did not.
    pub(super) fn token(&self, limits: &Limits<'_>) -> Result<String, String> {
        let (file, covering) = match self {
            Self::Token(token) => return Ok(token.clone()),
            Self::SignIns { file, covering } => (file, covering),
        };
        let mut whys: Vec<String> = Vec::new();
        for Companion { remote, resource } in covering {
            if !whys.is_empty() && !limits.has_time() {
                break;
            }
            match signins::access_token(file, remote, Some(resource), limits.wait()) {
                Ok(token) => return Ok(token),
                Err(error) => whys.push(said(&error)),
            }
        }
        Err(whys.join("; "))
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
pub(in crate::yard) fn given() -> Vec<Address> {
    match mode::variables() {
        Ok((endpoint, token)) => vec![Address {
            endpoint: bare(&endpoint),
            credential: Credential::Token(token),
        }],
        Err(missing) if missing.len() == 1 => Vec::new(),
        Err(_) => signed_in(),
    }
}

/// Every address that the two variables or a kept sign-in give a token for, whichever of them the
/// flush of this process sends to: the flush of a session without the variables sends to the
/// others. It asks for no token.
pub(in crate::yard) fn sendable() -> BTreeSet<String> {
    let named = mode::variables().ok().map(|(endpoint, _)| bare(&endpoint));
    let covered = signed_in().into_iter().map(|address| address.endpoint);
    named.into_iter().chain(covered).collect()
}

/// The Yard Servers that the person's kept sign-ins cover.
fn signed_in() -> Vec<Address> {
    let Ok(file) = signins::file() else {
        return Vec::new();
    };
    let mut by_endpoint: BTreeMap<String, Vec<Companion>> = BTreeMap::new();
    for companion in signins::companions(&file, mode::KIND) {
        let endpoint = bare(&companion.resource);
        by_endpoint.entry(endpoint).or_default().push(companion);
    }
    by_endpoint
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

/// `address` as the outbox names it, for which a trailing `/` is no part of it.
fn bare(address: &str) -> String {
    address.trim_end_matches('/').to_owned()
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
