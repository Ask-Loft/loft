//! The transport of a call to a remote: one request to the address as it is given followed by the
//! endpoint's path, with the bearer token, where there is one, in `Authorization` and nowhere
//! else, following no redirect, and abandoned once its time limit passes. It reads no answer:
//! the `Client` session reads refusals and renews a sign-in, and a sign-in reads the challenge.

use std::time::Duration;

use super::RemoteError;
use crate::machine::network::{self, Reply};

/// Where a request goes, the bearer token it carries, and its time limit.
pub struct Request<'a> {
    pub address: &'a str,
    pub token: Option<&'a str>,
    pub timeout: Duration,
}

impl Request<'_> {
    /// `method <address>/<path>`, with the token and the JSON `body` where given.
    ///
    /// # Errors
    ///
    /// The remote cannot be reached, or gives no answer within the time limit.
    pub fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<Reply, RemoteError> {
        let url = format!("{}/{path}", self.address);
        super::contactable(&url)?;
        let bearer = self.token.map(|token| format!("Bearer {token}"));
        let mut headers = vec![("Accept", "application/json")];
        if let Some(bearer) = &bearer {
            headers.push(("Authorization", bearer));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        network::call(method, &url, &headers, body, self.timeout).map_err(|reason| {
            RemoteError::Unreachable {
                address: self.address.to_owned(),
                reason,
            }
        })
    }
}
