//! A sign-in as `loft/remotes.json` keeps it: the six members every `loft` reads, for the
//! remote's own protected resource and the one refresh token; the issuer of the authorization
//! server and the companion resources, for a sign-in over them, read leniently; and the record of
//! a refresh whose answer has not been kept, read strictly. Only a sign-in for a protected
//! resource on the address's origin is one for that address, and a refresh changes only the
//! members it replaces.

use std::str::FromStr as _;

use loftspec::change::publish::PublishedAt as Time;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::MARGIN;
use crate::connect::remote::oauth::Issued;
use crate::connect::remote::{Lapse, RemoteError};
use crate::machine::network;

/// The member that records the protected resource of a refresh whose answer has not been kept.
const REFRESHING: &str = "refreshing";

/// The member that lists the companion resources of a sign-in over them.
const RESOURCES: &str = "resources";

/// Why a sign-in whose record of a refresh does not read has lapsed.
const UNREADABLE_RECORD: &str = "a recorded refresh does not read";

/// A sign-in to one remote: the token endpoint and resource it refreshes with, the client it was
/// issued to, its tokens, and when its access token expires, in UTC; for a sign-in over companion
/// resources, also the issuer of the authorization server and each companion resource. A sign-in
/// over the remote's protected resource alone is kept with neither, as an earlier `loft` keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignIn {
    pub token_endpoint: String,
    pub resource: String,
    pub client_id: String,
    pub access_token: String,
    pub expires_at: String,
    pub refresh_token: String,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub issuer: Option<String>,
    #[serde(
        default,
        deserialize_with = "companions",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub resources: Vec<Covered>,
}

/// A companion resource that a sign-in asked for: its identifier, its kind, and the access token
/// last issued for it, with when it expires and its lifetime in seconds, once a refresh has issued
/// one. An earlier `loft` keeps a token without its lifetime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Covered {
    pub resource: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires_in: Option<u64>,
}

impl Covered {
    /// Whether the access token has at `now` lived half of the lifetime it is kept with, or
    /// longer: no more than half of it is left. One kept without its lifetime has not.
    fn half_lived(&self, now: u64) -> bool {
        let expires = self.expires_at.as_deref().map(Time::from_str);
        let (Some(Ok(expires)), Some(lifetime)) = (expires, self.expires_in) else {
            return false;
        };
        expires.unix_seconds() <= now.saturating_add(lifetime / 2)
    }
}

/// A member that does not read, read as absent: what it would cover is then not covered, and a
/// lifetime is then not known.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).unwrap_or_default())
}

/// The companion resources, read leniently where each is an object: the derived reader would
/// also read a list of a companion's values, in their order, and a refresh could keep no token it
/// issued for that companion in a list.
fn companions<'de, D>(deserializer: D) -> Result<Vec<Covered>, D::Error>
where
    D: Deserializer<'de>,
{
    let listed = Value::deserialize(deserializer)?;
    let objects = listed
        .as_array()
        .is_some_and(|items| items.iter().all(Value::is_object));
    Ok(if objects {
        serde_json::from_value(listed).unwrap_or_default()
    } else {
        Vec::new()
    })
}

/// Whether `expires_at` falls within [`MARGIN`] of `now`, or does not read.
fn expiring(expires_at: &str, now: u64) -> bool {
    Time::from_str(expires_at).map_or(true, |expires| expires.unix_seconds() <= now + MARGIN)
}

/// The sign-in that an entry of `loft/remotes.json` keeps for an address, the protected resource
/// of a refresh it records, and whether it records each refresh.
pub(super) struct Kept {
    pub(super) sign_in: SignIn,
    pub(super) refreshing: Option<String>,
    /// Whether the entry holds `resources`, whether it reads or not: a sign-in over companion
    /// resources, whose every refresh is recorded.
    pub(super) records: bool,
}

impl Kept {
    /// The sign-in that `entries`, the entries of `loft/remotes.json` by address, keep for
    /// `address`, where it reads as one and its resource lies on the address's origin.
    ///
    /// # Errors
    ///
    /// There is no entry, or it is not a JSON object, or it does not read as a sign-in, or its
    /// resource reads as no `https` or `http` address. Or it is one for a protected resource on
    /// another origin, which an earlier `loft` could keep: it is no sign-in for the address and
    /// is neither refreshed nor sent, whatever refresh it records, and its error, unlike that of
    /// a missing one, names that resource. Or it records a refresh in a member that is not a
    /// string: a refresh that cannot be repeated may have rotated the refresh token, so none is
    /// sent, and it reads as lapsed.
    pub(super) fn find(entries: &Map<String, Value>, address: &str) -> Result<Self, RemoteError> {
        let none = || RemoteError::NoSignIn {
            address: address.to_owned(),
        };
        // The derived reader would also read a list of the members' values, in their order, and
        // a refresh could keep nothing it issued in a list.
        let entry = entries.get(address).filter(|entry| entry.is_object());
        let entry = entry.ok_or_else(none)?;
        let sign_in = SignIn::deserialize(entry).map_err(|_| none())?;
        // A resource that reads as no address lies on no origin, so it is not on another one.
        let origin = network::origin(&sign_in.resource).ok_or_else(none)?;
        if network::origin(address).as_ref() != Some(&origin) {
            return Err(RemoteError::SignInElsewhere {
                address: address.to_owned(),
                resource: sign_in.resource,
            });
        }
        let refreshing = match entry.get(REFRESHING) {
            None => None,
            Some(Value::String(resource)) => Some(resource.clone()),
            Some(_) => {
                return Err(RemoteError::Lapsed {
                    address: address.to_owned(),
                    error: Lapse::Unreadable(UNREADABLE_RECORD.to_owned()),
                });
            }
        };
        Ok(Self {
            sign_in,
            refreshing,
            records: entry.get(RESOURCES).is_some(),
        })
    }

    /// The identifier of the protected resource that an access token is wanted for: the
    /// remote's own, where `resource` is none or names it, and otherwise a companion resource
    /// that the sign-in lists on the origin of `address`.
    ///
    /// # Errors
    ///
    /// The sign-in does not list `resource` on that origin, so it does not cover it.
    pub(super) fn wanted(
        &self,
        address: &str,
        resource: Option<&str>,
    ) -> Result<String, RemoteError> {
        let own = &self.sign_in.resource;
        let Some(resource) = resource.filter(|resource| resource != own) else {
            return Ok(own.clone());
        };
        if self.companion(resource).is_some() && network::same_origin(resource, address) {
            Ok(resource.to_owned())
        } else {
            Err(RemoteError::NotCovered {
                address: address.to_owned(),
                resource: resource.to_owned(),
            })
        }
    }

    /// The identifier of the first companion resource of `kind` that the sign-in lists on the
    /// origin of `address`, if it lists one: elsewhere, no token would be sent to it.
    pub(super) fn of_kind(&self, address: &str, kind: &str) -> Option<String> {
        let mut listed = self.sign_in.resources.iter();
        listed
            .find(|covered| {
                covered.kind == kind && network::same_origin(&covered.resource, address)
            })
            .map(|covered| covered.resource.clone())
    }

    /// The companion resource of the identifier `resource` that the sign-in lists, if it lists
    /// one.
    fn companion(&self, resource: &str) -> Option<&Covered> {
        let mut listed = self.sign_in.resources.iter();
        listed.find(|covered| covered.resource == resource)
    }

    /// The access token kept for `resource`, where it expires later than five minutes after
    /// `now`, whether or not a refresh is recorded.
    pub(super) fn fresh(&self, resource: &str, now: u64) -> Option<String> {
        let (token, expires_at) = if resource == self.sign_in.resource {
            (&self.sign_in.access_token, &self.sign_in.expires_at)
        } else {
            let covered = self.companion(resource)?;
            (covered.access_token.as_ref()?, covered.expires_at.as_ref()?)
        };
        (!expiring(expires_at, now)).then(|| token.clone())
    }

    /// The access token kept for `resource`, where it needs no refresh: the sign-in records none,
    /// the token expires later than five minutes after `now`, and, for a companion resource kept
    /// with its token's lifetime, less than half of that has passed. The sending of Yard Log alone
    /// asks for a companion resource's token; a connected command asks for the remote's own, which
    /// is kept without its lifetime.
    pub(super) fn live(&self, resource: &str, now: u64) -> Option<String> {
        let half_lived = resource != self.sign_in.resource
            && self
                .companion(resource)
                .is_some_and(|covered| covered.half_lived(now));
        if self.refreshing.is_some() || half_lived {
            return None;
        }
        self.fresh(resource, now)
    }
}

/// Records in `entry`, a sign-in as the file keeps it, that a refresh for `resource` is about to
/// be sent.
pub(super) fn record(entry: &mut Value, resource: &str) {
    if let Some(members) = entry.as_object_mut() {
        members.insert(REFRESHING.to_owned(), Value::from(resource));
    }
}

/// Removes from `entry` the record of a refresh.
pub(super) fn unrecord(entry: &mut Value) {
    if let Some(members) = entry.as_object_mut() {
        members.remove(REFRESHING);
    }
}

/// Keeps in `entry` what a refresh for `resource` issued: the access token and its expiry where
/// the entry keeps that resource's, at the top for `own`, the remote's protected resource, and in
/// its object of `resources` for a companion resource, there with the token's lifetime; the
/// refresh token, for the whole sign-in; and no record. Every other member is kept as it was.
pub(super) fn keep_issued(entry: &mut Value, own: &str, resource: &str, issued: &Issued) {
    let token = |members: &mut Map<String, Value>| {
        members.insert("accessToken".to_owned(), Value::from(&*issued.access_token));
        members.insert("expiresAt".to_owned(), Value::from(&*issued.expires_at));
    };
    let Some(members) = entry.as_object_mut() else {
        return;
    };
    if resource == own {
        token(members);
    } else if let Some(listed) = members
        .get_mut(RESOURCES)
        .and_then(Value::as_array_mut)
        .and_then(|listed| listed.iter_mut().find(|covered| names(covered, resource)))
        .and_then(Value::as_object_mut)
    {
        token(listed);
        listed.insert("expiresIn".to_owned(), Value::from(issued.expires_in));
    }
    members.insert(
        "refreshToken".to_owned(),
        Value::from(&*issued.refresh_token),
    );
    members.remove(REFRESHING);
}

/// Whether `covered`, an object of `resources`, is the companion resource `resource`.
fn names(covered: &Value, resource: &str) -> bool {
    covered.get("resource").and_then(Value::as_str) == Some(resource)
}
