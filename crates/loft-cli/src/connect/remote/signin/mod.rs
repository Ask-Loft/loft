//! Signing in to a remote through OAuth 2.0: the authorization server is learned from the
//! remote's challenge (RFC 9728, RFC 8414), `loft` registers itself as a public native client
//! (RFC 7591), and the authorization code grant with PKCE (RFC 7636) runs on a redirect to a
//! loopback port of its own (RFC 8252), naming the remote's protected resource and each companion
//! resource kept (RFC 8707), so that the person consents once. The code is exchanged for the
//! remote's protected resource alone; `signins` keeps the sign-in and refreshes it.

mod browser;
mod companions;
mod discovery;
mod listener;

use std::process::Child;
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use self::discovery::Discovered;
use self::listener::{Callback, Listener, Waited};
use super::oauth::{Issued, TokenError, asked, issued, now, token};
use super::signins::{Covered, SignIn};
use super::wire::{self, base64url, query};
use super::{RemoteError, Whose};
use crate::out::errln;

/// How long a sign-in waits for the browser to come back, the lifetime of an authorization
/// request.
const CALLBACK_LIMIT: Duration = Duration::from_mins(5);

/// The redirect URI `loft` registers; each sign-in redirects to a port of its own on it.
const REGISTERED_REDIRECT: &str = "http://127.0.0.1/callback";

/// Signs the person in to the remote at `address`, the remote of `whose`, opening the browser
/// unless `open_browser` is false, and gives the sign-in to keep.
///
/// # Errors
///
/// The remote's challenge or metadata cannot be followed, the authorization server refuses, or
/// the browser does not come back within five minutes.
pub fn sign_in(
    address: &str,
    whose: Whose<'_>,
    open_browser: bool,
    timeout: Duration,
) -> Result<SignIn, RemoteError> {
    let failed = |reason: String| RemoteError::SignIn {
        address: address.to_owned(),
        reason,
    };
    let discovered = discovery::discover(address, whose, timeout)?;
    let listener = Listener::bind().map_err(|error| failed(error.to_string()))?;
    let client_id = register(&discovered, timeout).map_err(failed)?;
    let verifier = random(32).map_err(failed)?;
    let state = random(16).map_err(failed)?;
    let redirect_uri = listener.redirect_uri();
    let url = authorization_url(&discovered, &client_id, &redirect_uri, &state, &verifier);
    errln!("To sign in to {address}, open this address in a browser:\n\n  {url}\n");
    let browser = opened(&url, open_browser);
    let code = code(listener.wait(&state, CALLBACK_LIMIT, browser)).map_err(failed)?;
    let answer = token(
        &discovered.token_endpoint,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
            ("client_id", &client_id),
            ("code_verifier", &verifier),
            ("resource", &discovered.resource),
        ],
        timeout,
    )
    .map_err(|error| failed(error.to_string()))?;
    let issued = issued(&answer, None).ok_or_else(|| failed(TokenError::Unreadable.to_string()))?;
    Ok(kept(discovered, client_id, issued))
}

/// The address of the authorization request: the remote's protected resource in the first
/// `resource`, then each companion resource kept in a `resource` of its own, and the scope asked
/// of them all, with PKCE.
fn authorization_url(
    discovered: &Discovered,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    verifier: &str,
) -> String {
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    let mut pairs = vec![
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("scope", discovered.scope.as_str()),
        ("resource", discovered.resource.as_str()),
    ];
    let companions = discovered.companions.iter();
    pairs.extend(companions.map(|companion| ("resource", companion.resource.as_str())));
    pairs.extend([
        ("state", state),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ]);
    let separator = if discovered.authorization_endpoint.contains('?') {
        '&'
    } else {
        '?'
    };
    format!(
        "{}{separator}{}",
        discovered.authorization_endpoint,
        query(&pairs)
    )
}

/// The browser opened at `url`, unless `open_browser` is false; none, with a word on standard
/// error, where none can be opened.
fn opened(url: &str, open_browser: bool) -> Option<Child> {
    if !open_browser {
        return None;
    }
    let started = browser::open(url);
    if started.is_none() {
        errln!("No browser could be opened: open the address above.");
    }
    started
}

/// The authorization code that the wait for the browser gave, or why it gave none.
fn code(waited: Result<Callback, Waited>) -> Result<String, String> {
    match waited {
        Ok(Callback::Code(code)) => Ok(code),
        Ok(Callback::Error(error)) => Err(format!("the authorization server answered `{error}`")),
        Err(Waited::TimedOut) => Err("the browser did not return within 5 minutes".to_owned()),
        Err(Waited::Failed(error)) => Err(error.to_string()),
    }
}

/// The sign-in to keep from what `discovered` learned, the client `client_id` and what the
/// exchange `issued`: for a sign-in over companion resources, with the issuer and each companion
/// resource, which holds no access token until a refresh issues one; for one over the remote's
/// protected resource alone, with neither.
fn kept(discovered: Discovered, client_id: String, issued: Issued) -> SignIn {
    let over_companions = !discovered.companions.is_empty();
    let resources = discovered.companions.into_iter().map(|companion| Covered {
        resource: companion.resource,
        kind: companion.kind,
        access_token: None,
        expires_at: None,
        expires_in: None,
    });
    SignIn {
        token_endpoint: discovered.token_endpoint,
        resource: discovered.resource,
        client_id,
        access_token: issued.access_token,
        expires_at: issued.expires_at,
        refresh_token: issued.refresh_token,
        issuer: over_companions.then_some(discovered.issuer),
        resources: resources.collect(),
    }
}

/// `bytes` random bytes from the system's source, in base64url.
fn random(bytes: usize) -> Result<String, String> {
    let mut buffer = vec![0; bytes];
    getrandom::fill(&mut buffer).map_err(|error| error.to_string())?;
    Ok(base64url(&buffer))
}

/// Registers `loft` with the authorization server as a public native client, and gives its id.
fn register(discovered: &Discovered, timeout: Duration) -> Result<String, String> {
    let body = json!({
        "client_name": "loft",
        "redirect_uris": [REGISTERED_REDIRECT],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    let reply = asked(
        "POST",
        &discovered.registration_endpoint,
        &[("Content-Type", "application/json")],
        Some(body.to_string().as_bytes()),
        timeout,
    )?;
    let answer = serde_json::from_slice::<Value>(&reply.body).unwrap_or(Value::Null);
    match answer["client_id"].as_str() {
        Some(client) if (200..300).contains(&reply.status) => Ok(client.to_owned()),
        _ => Err(refused(
            reply.status,
            reply.retry_after.as_deref(),
            answer["error"].as_str(),
            now(),
        )),
    }
}

/// Why a registration answered `status` was refused: the OAuth `error` it gave, or else the
/// status; and for a `429`, the authorization server's limit and when to try again, the wait that
/// `retry_after` asks for at `now` in minutes rounded up and at least 1, or later where none reads.
fn refused(status: u16, retry_after: Option<&str>, error: Option<&str>, now: u64) -> String {
    let named = error.map_or_else(
        || format!("the status {status}"),
        |error| format!("`{error}`"),
    );
    let refused = format!("the registration was refused with {named}");
    if status != 429 {
        return refused;
    }
    let wait = retry_after.and_then(|value| wire::retry_after(value, now));
    let when = match wait.map(|seconds| seconds.div_ceil(60).max(1)) {
        Some(1) => "in 1 minute".to_owned(),
        Some(minutes) => format!("in {minutes} minutes"),
        None => "later".to_owned(),
    };
    format!(
        "{refused}: the sign-ins from this network address have reached the authorization \
         server's limit, try again {when}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pkce_example_of_rfc_7636_gives_its_challenge() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            base64url(&Sha256::digest(verifier.as_bytes())),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_verifier_is_43_unreserved_characters_drawn_anew_each_time() {
        let (first, second) = (random(32).unwrap(), random(32).unwrap());
        assert_eq!(first.len(), 43);
        assert!(
            first
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        );
        assert_ne!(first, second);
    }

    #[test]
    fn a_refused_registration_names_its_oauth_error_or_else_the_status() {
        let error = refused(400, None, Some("invalid_client_metadata"), 0);
        assert_eq!(
            error,
            "the registration was refused with `invalid_client_metadata`"
        );
        // A wait is given for the limit alone.
        let status = refused(503, Some("60"), None, 0);
        assert_eq!(status, "the registration was refused with the status 503");
    }

    #[test]
    fn a_limited_registration_gives_the_wait_in_minutes_rounded_up() {
        let date = "Sun, 06 Nov 1994 08:49:37 GMT";
        for (retry_after, now, wait) in [
            ("60", 0, "1 minute"),
            ("61", 0, "2 minutes"),
            ("840", 0, "14 minutes"),
            (date, 784_111_777 - 121, "3 minutes"),
            ("0", 0, "1 minute"),
            (date, 784_111_777 + 1, "1 minute"),
        ] {
            let said = refused(429, Some(retry_after), None, now);
            assert_eq!(said, limited("the status 429", &format!("in {wait}")));
        }
    }

    #[test]
    fn a_limited_registration_without_a_wait_that_reads_says_to_try_again_later() {
        for retry_after in [None, Some("soon")] {
            let said = refused(429, retry_after, None, 0);
            assert_eq!(said, limited("the status 429", "later"));
        }
    }

    #[test]
    fn a_limited_registration_with_an_oauth_error_names_it_and_the_limit() {
        let said = refused(429, Some("60"), Some("slow_down"), 0);
        assert_eq!(said, limited("`slow_down`", "in 1 minute"));
    }

    /// The words for a limited registration refused with `named`, to be tried again `when`.
    fn limited(named: &str, when: &str) -> String {
        format!(
            "the registration was refused with {named}: the sign-ins from this network address \
             have reached the authorization server's limit, try again {when}"
        )
    }
}
