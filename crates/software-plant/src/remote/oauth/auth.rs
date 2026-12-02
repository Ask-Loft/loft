//! What the authorization server holds and how it moves: the registered clients, the codes it
//! issued until they are exchanged, each sign-in with its access tokens, and its refresh tokens
//! with their rotations. The endpoints read each request and the scenario's overrides; every
//! transition of OAuth's state happens here.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::Grant;
use crate::remote::wire::{base64url, sha256};

/// The answer to a refresh: a rotation's, or the answer of an earlier rotation repeated.
pub(super) enum Refreshed {
    Rotated(Value),
    Repeated(Value),
}

/// A code exchange as the token request presents it.
pub(super) struct Exchange<'a> {
    pub(super) code: &'a str,
    pub(super) client_id: &'a str,
    pub(super) redirect_uri: &'a str,
    pub(super) verifier: &'a str,
}

/// An authorization code, until it is exchanged: the resources and the scopes its authorization
/// request named.
pub(super) struct Code {
    pub(super) client_id: String,
    pub(super) redirect_uri: String,
    pub(super) challenge: String,
    pub(super) resources: Vec<String>,
    pub(super) scopes: Vec<String>,
    pub(super) used: bool,
}

/// A refresh token: the sign-in it belongs to, and its rotation, once it has been rotated.
struct Refresh {
    family: usize,
    client_id: String,
    rotated: Option<Rotation>,
}

/// A refresh token's rotation: the resource it named, the answer it got, which issued its
/// successor, and when.
struct Rotation {
    resource: String,
    answer: Value,
    at: Instant,
}

/// One sign-in: the resources it holds, the scopes it was granted, its access tokens, and whether
/// it was revoked.
struct Family {
    resources: Vec<String>,
    scopes: Vec<String>,
    access: Vec<Access>,
    revoked: bool,
}

impl Family {
    /// Whether the sign-in holds `resource`.
    fn holds(&self, resource: &str) -> bool {
        self.resources.iter().any(|held| held == resource)
    }
}

/// An access token: the protected resource it was issued for alone, and the moment it expires.
struct Access {
    token: String,
    resource: String,
    expires: Instant,
}

/// An access token to issue: the protected resource it is for, the scopes that resource accepts,
/// and how many seconds it lasts.
pub(super) struct Issued<'a> {
    pub(super) resource: &'a str,
    pub(super) accepted: &'a [String],
    pub(super) expires_in: u64,
}

/// What the authorization server holds.
#[derive(Default)]
pub(crate) struct Auth {
    clients: HashMap<String, Vec<String>>,
    codes: HashMap<String, Code>,
    refresh: HashMap<String, Refresh>,
    families: Vec<Family>,
    issued: u64,
    refreshes: usize,
    /// How far the test moved the clock on from the machine's.
    moved: Duration,
}

impl Auth {
    /// The simulator's time: the machine's, moved on by the test.
    fn now(&self) -> Instant {
        Instant::now() + self.moved
    }

    fn next(&mut self, kind: &str) -> String {
        self.issued += 1;
        format!("{kind}-{}", self.issued)
    }

    /// Whether `token` is an access token issued for `resource`, not yet expired, by a sign-in
    /// that was not revoked.
    pub(crate) fn admits_at(&self, resource: &str, token: &str) -> bool {
        self.families.iter().any(|family| {
            !family.revoked
                && family.access.iter().any(|access| {
                    access.token == token
                        && access.resource == resource
                        && self.now() < access.expires
                })
        })
    }

    /// Begins a sign-in that holds `resources`, granted `scopes`, and gives its family.
    fn sign_in(&mut self, resources: Vec<String>, scopes: Vec<String>) -> usize {
        self.families.push(Family {
            resources,
            scopes,
            access: Vec::new(),
            revoked: false,
        });
        self.families.len() - 1
    }

    /// Issues an access token in the sign-in `family` for `token.resource` alone, and gives it with
    /// its scope: the sign-in's scopes, in their order, that the resource accepts, separated by
    /// spaces.
    fn access(&mut self, family: usize, token: &Issued) -> (String, String) {
        let access = self.next("access");
        let expires = self.now() + Duration::from_secs(token.expires_in);
        let family = &mut self.families[family];
        family.access.push(Access {
            token: access.clone(),
            resource: token.resource.to_owned(),
            expires,
        });
        let scopes = family.scopes.iter();
        let narrowed: Vec<&str> = scopes
            .filter(|scope| token.accepted.contains(scope))
            .map(String::as_str)
            .collect();
        (access, narrowed.join(" "))
    }

    /// Issues a refresh token of the sign-in `family` to `client_id`.
    fn refresh_token(&mut self, family: usize, client_id: &str) -> String {
        let refresh = self.next("refresh");
        self.refresh.insert(
            refresh.clone(),
            Refresh {
                family,
                client_id: client_id.to_owned(),
                rotated: None,
            },
        );
        refresh
    }

    /// Issues an access token for `token.resource` and a refresh token in the sign-in `family`,
    /// as the answer of the token endpoint.
    fn issue(&mut self, family: usize, client_id: &str, token: &Issued) -> Value {
        let (access, scope) = self.access(family, token);
        let refresh = self.refresh_token(family, client_id);
        json!({
            "access_token": access,
            "token_type": "Bearer",
            "expires_in": token.expires_in,
            "refresh_token": refresh,
            "scope": scope,
            "resource": token.resource,
        })
    }

    /// Whether a refresh token rotated as `rotation`, presented again for `resource`, is answered
    /// again: for the resource its rotation named, within `grace` of its rotation, and before its
    /// successor has itself rotated.
    fn repeats(&self, rotation: &Rotation, resource: &str, grace: Duration) -> bool {
        let successor_rotated = rotation.answer["refresh_token"]
            .as_str()
            .and_then(|successor| self.refresh.get(successor))
            .is_some_and(|successor| successor.rotated.is_some());
        rotation.resource == resource && self.now() < rotation.at + grace && !successor_rotated
    }

    /// A registered client and a new sign-in for it, without a browser, over `resources`, one or
    /// more, each named once, as its caller ensures, each with the scopes it accepts: an access
    /// token for each resource alone, and one refresh token. The sign-in is granted every scope
    /// that one of its resources accepts.
    pub(crate) fn grant(&mut self, expires_in: u64, resources: &[(String, Vec<String>)]) -> Grant {
        let client_id = self.next("client");
        self.clients.insert(client_id.clone(), Vec::new());
        let mut scopes: Vec<String> = Vec::new();
        for scope in resources.iter().flat_map(|(_, accepted)| accepted) {
            if !scopes.contains(scope) {
                scopes.push(scope.clone());
            }
        }
        let held = resources.iter().map(|(resource, _)| resource.clone());
        let family = self.sign_in(held.collect(), scopes);
        let mut access = BTreeMap::new();
        let mut first = None;
        for (resource, accepted) in resources {
            let token = Issued {
                resource,
                accepted,
                expires_in,
            };
            let (issued, _) = self.access(family, &token);
            first.get_or_insert_with(|| issued.clone());
            access.insert(resource.clone(), issued);
        }
        let refresh_token = self.refresh_token(family, &client_id);
        Grant {
            client_id,
            access_token: first.unwrap_or_default(),
            refresh_token,
            expires_in,
            access,
        }
    }

    /// Registers a client with its redirect URIs, and gives its identifier.
    pub(super) fn register(&mut self, uris: Vec<String>) -> String {
        let client_id = self.next("client");
        self.clients.insert(client_id.clone(), uris);
        client_id
    }

    /// Whether `client_id` is a registered client with `redirect_uri` among its redirects, a
    /// loopback redirect matching on any port.
    pub(super) fn redirects_to(&self, client_id: &str, redirect_uri: &str) -> bool {
        self.clients.get(client_id).is_some_and(|uris| {
            uris.iter().any(|uri| {
                uri == redirect_uri || (loopback(uri) && portless(uri) == portless(redirect_uri))
            })
        })
    }

    /// Issues an authorization code for `code`, and gives it.
    pub(super) fn issue_code(&mut self, code: Code) -> String {
        let issued = self.next("code");
        self.codes.insert(issued.clone(), code);
        issued
    }

    /// Exchanges `presented` for `token.resource`, judged in order: a code the simulator issued,
    /// not yet exchanged, that its client presents with its redirect and its verifier, or
    /// `invalid_grant`; then a resource that the code's authorization request named, or
    /// `invalid_target`. Otherwise the code is used up, and begins a sign-in that holds every
    /// resource its authorization request named; the answer is the token endpoint's.
    pub(super) fn exchange(
        &mut self,
        presented: &Exchange,
        token: &Issued,
    ) -> Result<Value, &'static str> {
        let code = self.codes.get_mut(presented.code).ok_or("invalid_grant")?;
        let verified = base64url(&sha256(presented.verifier.as_bytes())) == code.challenge;
        if code.used
            || code.client_id != presented.client_id
            || code.redirect_uri != presented.redirect_uri
            || !verified
        {
            return Err("invalid_grant");
        }
        if !code.resources.iter().any(|held| held == token.resource) {
            return Err("invalid_target");
        }
        code.used = true;
        let resources = code.resources.clone();
        let (client_id, scopes) = (code.client_id.clone(), code.scopes.clone());
        let family = self.sign_in(resources, scopes);
        Ok(self.issue(family, &client_id, token))
    }

    /// Refreshes `presented`, presented by `client_id`, for `token.resource`, judged in order: a
    /// refresh token the simulator knows, of `client_id`, of a sign-in not revoked, or
    /// `invalid_grant`; then, for a rotated one, its rotation's answer where it repeats within
    /// `grace`, and otherwise `invalid_grant` with its sign-in revoked as a reuse; then a
    /// resource the sign-in holds, or `invalid_target`. Otherwise the refresh token rotates, and
    /// the answer is the token endpoint's.
    pub(super) fn refresh(
        &mut self,
        presented: &str,
        client_id: &str,
        token: &Issued,
        grace: Duration,
    ) -> Result<Refreshed, &'static str> {
        let entry = self.refresh.get(presented).ok_or("invalid_grant")?;
        let family = entry.family;
        if entry.client_id != client_id || self.families[family].revoked {
            return Err("invalid_grant");
        }
        if let Some(rotation) = &entry.rotated {
            if self.repeats(rotation, token.resource, grace) {
                return Ok(Refreshed::Repeated(rotation.answer.clone()));
            }
            self.families[family].revoked = true;
            return Err("invalid_grant");
        }
        if !self.families[family].holds(token.resource) {
            return Err("invalid_target");
        }
        let answer = self.issue(family, client_id, token);
        let at = self.now();
        if let Some(entry) = self.refresh.get_mut(presented) {
            entry.rotated = Some(Rotation {
                resource: token.resource.to_owned(),
                answer: answer.clone(),
                at,
            });
        }
        self.refreshes += 1;
        Ok(Refreshed::Rotated(answer))
    }

    /// How many refreshes rotated a refresh token.
    pub(crate) fn refreshes(&self) -> usize {
        self.refreshes
    }

    /// Moves the simulator's clock on by `by`.
    pub(crate) fn advance(&mut self, by: Duration) {
        self.moved += by;
    }
}

/// Whether `uri` is `http` on the loopback interface.
pub(super) fn loopback(uri: &str) -> bool {
    uri.strip_prefix("http://").is_some_and(|rest| {
        let host = rest.split(['/', '?']).next().unwrap_or_default();
        let host = host.rsplit_once(':').map_or(host, |(host, _)| host);
        matches!(host, "127.0.0.1" | "[::1]" | "localhost")
    })
}

/// A URI without the port of its authority, for matching a loopback redirect.
pub(super) fn portless(uri: &str) -> String {
    let Some(rest) = uri.strip_prefix("http://") else {
        return uri.to_owned();
    };
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host);
    format!("http://{host}{path}")
}
