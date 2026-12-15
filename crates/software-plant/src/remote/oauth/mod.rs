//! The remote's authorization server, as OAuth 2.0 shapes it: the protected resource metadata
//! (RFC 9728), the authorization server metadata (RFC 8414), dynamic registration of public
//! clients (RFC 7591), the authorization code grant with PKCE (RFC 7636) on a loopback redirect
//! whose port may differ from the registered one (RFC 8252), one sign-in over each protected
//! resource its authorization request names (RFC 8707) with an access token for one resource
//! alone, and refresh tokens that rotate on every use, with a grace window for one presented again
//! for the resource its rotation named and the whole sign-in revoked otherwise. Its clock runs
//! from the machine's, moved on by the test.
//!
//! What the server holds and how it moves lies in `auth`; each endpoint lies in a module of its
//! own, the metadata documents in `metadata` and the serving of companion resources in
//! `companions`. The second port's router lies here, above both.

mod auth;
mod authorize;
mod companions;
mod metadata;
mod register;
mod token;

use std::collections::BTreeMap;

use super::wire::{pairs, value, well_known};
use super::{Metadata, RESOURCE, State, only};
use crate::http::{Request, Response};

pub(super) use auth::Auth;
pub(super) use authorize::authorize;
pub(super) use metadata::{
    document_metadata, metadata_naming_elsewhere, resource_metadata, server_metadata,
};
pub(super) use register::register;
pub(super) use token::{refreshing, token};

/// A sign-in that the simulator issued: the client it was issued to and its tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub client_id: String,
    /// The access token issued for the first resource the sign-in holds.
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    /// The access token issued for each resource the sign-in holds, by the resource.
    pub access: BTreeMap<String, String>,
}

impl State {
    pub(super) fn issuer(&self) -> String {
        format!("{}/auth", self.origin)
    }

    pub(super) fn resource(&self) -> String {
        format!("{}{}", self.origin, super::RESOURCE)
    }

    /// The scopes that `resource` accepts, if the scenario serves it: the document's protected
    /// resource, or a companion resource whose metadata vouches for it.
    pub(crate) fn accepted(&self, resource: &str) -> Option<Vec<String>> {
        if resource == self.resource() {
            return Some(self.document_scopes());
        }
        self.companion_scopes(resource)
    }
}

/// A query string or a form-encoded body, read by field.
struct Form(Vec<(String, String)>);

impl Form {
    fn read(text: &str) -> Self {
        Self(pairs(text))
    }

    /// The value of the field `name`, or nothing.
    fn field(&self, name: &str) -> String {
        value(&self.0, name).unwrap_or_default().to_owned()
    }

    /// Every value of the field `name`, in the order given.
    fn fields(&self, name: &str) -> Vec<String> {
        let named = self.0.iter().filter(|(field, _)| field == name);
        named.map(|(_, value)| value.clone()).collect()
    }
}

/// The answer of the second port, which stands for another origin: the metadata of each companion
/// resource placed there, as its scenario serves it, and of the document's protected resource for
/// a scenario that places it there; `not_found` to every other request.
pub(crate) fn elsewhere(state: &mut State, request: &Request) -> Response {
    let moved = state.scenario.metadata == Metadata::OnAnotherOrigin
        && request.path == well_known(RESOURCE);
    if moved {
        let metadata = document_metadata(state, state.metadata_origin());
        return only("GET", request, || Response::json(200, &metadata));
    }
    state.metadata_answer(request, true)
}
