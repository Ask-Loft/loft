//! The OAuth 2.0 protocol a sign-in speaks over the network, and nothing it keeps: the metadata
//! documents it reads (RFC 9728, RFC 8414), each answer read up to a limit, and the token
//! endpoint's answers. `signin` runs a sign-in over it, and `signins` keeps and refreshes what
//! it issues.

use std::time::Duration;

use loftspec::change::publish::PublishedAt as Time;
use serde_json::Value;

use super::wire::query;
use crate::machine::network::{self, Reply};

/// The path that protected resource metadata lies under (RFC 9728).
pub(super) const RESOURCE_METADATA: &str = "/.well-known/oauth-protected-resource";
/// The path that authorization server metadata lies under (RFC 8414).
pub(super) const SERVER_METADATA: &str = "/.well-known/oauth-authorization-server";

/// The most bytes read of an answer to a sign-in's request for metadata, a registration or
/// tokens: 1 MiB, since each is a small JSON object, and the address of each but the first
/// comes from an answer before it.
const ANSWER_LIMIT: u64 = 1 << 20;

/// A sign-in's request for metadata, a registration or tokens: `method` of `url` with `headers`
/// and `body`, within `timeout`, its answer read up to [`ANSWER_LIMIT`].
pub(super) fn asked(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<Reply, String> {
    network::call_within(ANSWER_LIMIT, method, url, headers, body, timeout)
}

/// The JSON object at `url`, an address a sign-in may contact.
pub(super) fn fetch(url: &str, timeout: Duration) -> Result<Value, String> {
    let reply = get(url, timeout).map_err(|error| format!("{url}: {error}"))?;
    document(url, &reply)
}

/// The answer to a `GET` of `url` that asks for JSON, or why none came in full within `timeout`.
pub(super) fn get(url: &str, timeout: Duration) -> Result<Reply, String> {
    asked("GET", url, &[("Accept", "application/json")], None, timeout)
}

/// The JSON object that `reply`, the answer to a `GET` of `url`, holds where it is answered
/// `200`; otherwise its status, named with `url`.
pub(super) fn document(url: &str, reply: &Reply) -> Result<Value, String> {
    serde_json::from_slice::<Value>(&reply.body)
        .ok()
        .filter(|value| reply.status == 200 && value.is_object())
        .ok_or_else(|| {
            format!(
                "{url} answered {} without a metadata document",
                reply.status
            )
        })
}

/// Why the token endpoint gave no tokens: it refused with an OAuth error; it could not be
/// reached, or gave no answer that refuses; or it answered with what does not read, which may
/// follow a rotation of the refresh token presented.
#[derive(Debug)]
pub enum TokenError {
    Refused(String),
    Unreachable(String),
    Unreadable,
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(error) => write!(formatter, "the token endpoint refused with `{error}`"),
            Self::Unreachable(reason) => {
                write!(formatter, "the token endpoint cannot be reached: {reason}")
            }
            Self::Unreadable => formatter.write_str("the token answer does not read"),
        }
    }
}

/// A form-encoded `POST` of `form` to `endpoint`, its JSON answer; a refusal only where the
/// answer is an OAuth error, a `400` or `401` that names its `error`.
pub(super) fn token(
    endpoint: &str,
    form: &[(&str, &str)],
    timeout: Duration,
) -> Result<Value, TokenError> {
    let reply = asked(
        "POST",
        endpoint,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(query(form).as_bytes()),
        timeout,
    )
    .map_err(TokenError::Unreachable)?;
    let answer = serde_json::from_slice::<Value>(&reply.body).unwrap_or(Value::Null);
    match (reply.status, answer["error"].as_str()) {
        (200..=299, _) => Ok(answer),
        // Only an OAuth error answer refuses the grant; any other failure may pass.
        (400 | 401, Some(error)) => Err(TokenError::Refused(error.to_owned())),
        (status, _) => Err(TokenError::Unreachable(format!(
            "the token endpoint answered {status}"
        ))),
    }
}

/// What a token answer issues: the access token, when it expires, in UTC, its lifetime in seconds,
/// and the refresh token.
pub struct Issued {
    pub access_token: String,
    pub expires_at: String,
    pub expires_in: u64,
    pub refresh_token: String,
}

/// What a token answer issues, keeping `previous` as the refresh token where the answer names
/// none.
pub(super) fn issued(answer: &Value, previous: Option<&str>) -> Option<Issued> {
    if !answer["token_type"]
        .as_str()?
        .eq_ignore_ascii_case("bearer")
    {
        return None;
    }
    let expires_in = answer["expires_in"].as_u64()?;
    let refresh = answer["refresh_token"].as_str().or(previous)?;
    Some(Issued {
        access_token: answer["access_token"].as_str()?.to_owned(),
        expires_at: expires_at(expires_in),
        expires_in,
        refresh_token: refresh.to_owned(),
    })
}

/// The time `expires_in` seconds from now, as a sign-in keeps it.
pub(super) fn expires_at(expires_in: u64) -> String {
    Time::from_unix_seconds(now().saturating_add(expires_in))
        .map_or_else(|_| String::new(), |time| time.to_string())
}

/// The time now in seconds since the Unix epoch, or the epoch where the system clock does not
/// read.
pub(super) fn now() -> u64 {
    super::now().unwrap_or(0)
}
