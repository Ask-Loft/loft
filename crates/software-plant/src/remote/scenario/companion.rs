//! The protected resources beside the document's that a scenario lists as companions, and how
//! it places and misserves each one: on the simulator's origin or on the second port of the
//! loopback interface that stands for another origin, with the scopes its own metadata lists and
//! the one fault, if any, its scenario serves that metadata with. The authorization server serves
//! them as `oauth::companions` says. A companion resource has no routes of its own, unless its
//! scenario puts a Yard Server simulator behind it, which `remote::yard` serves.

use serde_json::{Value, json};

use super::{Metadata, RemoteScenario};
use crate::remote::RESOURCE;
use crate::remote::wire::well_known;
use crate::yard_server::{Batches, Behavior};

/// The member of a protected resource metadata document that lists the companion resources.
pub(crate) const COMPANION_RESOURCES: &str = "companion_resources";

/// How a companion resource's protected resource metadata is served: as a document, or not
/// found, or with the connection closed before an answer, or held open without one.
pub(crate) enum Served {
    Metadata(Value),
    Unreadable,
    Unanswered,
    Held,
}

/// A protected resource that the document's protected resource metadata lists as a companion:
/// its kind, its path on its origin, whether that origin is another than the simulator's, the
/// scopes its own metadata lists, the fault its scenario serves that metadata with, if any, and
/// how the Yard Server simulator behind it behaves, if there is one.
#[derive(Clone, Debug)]
pub struct Companion {
    kind: String,
    path: String,
    /// Whether the resource lies on the second port, which stands for another origin.
    elsewhere: bool,
    scopes: Vec<String>,
    fault: Option<CompanionFault>,
    yard_server: Option<Behavior>,
}

impl Companion {
    /// A companion resource of `kind` at `/<kind>` on the simulator's origin, whose protected
    /// resource metadata lists `scopes` and is served faithfully.
    #[must_use]
    pub fn new(kind: &str, scopes: &[&str]) -> Self {
        Self {
            kind: kind.to_owned(),
            path: format!("/{kind}"),
            elsewhere: false,
            scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
            fault: None,
            yard_server: None,
        }
    }

    /// Places the resource at `path` on its origin: a path that begins with `/`, and may end in
    /// a query.
    ///
    /// # Panics
    ///
    /// `path` does not begin with `/`.
    #[must_use]
    pub fn at(mut self, path: &str) -> Self {
        assert!(
            path.starts_with('/'),
            "a companion resource's path begins with `/`: {path:?}"
        );
        path.clone_into(&mut self.path);
        self
    }

    /// Places the resource on another origin: a second port of the loopback interface, which
    /// records its requests apart. Its metadata is served there as its scenario serves it,
    /// faithfully or with its fault; and the remote does not serve the resource, so that an
    /// authorization request or a token request that names it is refused `invalid_target`.
    #[must_use]
    pub fn elsewhere(mut self) -> Self {
        self.elsewhere = true;
        self
    }

    /// Serves the resource's metadata with `fault`, in place of any fault named before.
    #[must_use]
    pub fn faulty(mut self, fault: CompanionFault) -> Self {
        self.fault = Some(fault);
        self
    }

    /// Puts a Yard Server simulator that behaves as `behavior` behind the resource: it answers
    /// each request under the resource's address, and admits the access tokens that the remote
    /// issued for the resource alone.
    #[must_use]
    pub fn before_yard_server(mut self, behavior: Behavior) -> Self {
        self.yard_server = Some(behavior);
        self
    }

    /// A new Yard Server simulator to stand behind the resource, holding nothing yet, if its
    /// scenario puts one there.
    pub(crate) fn yard_server(&self) -> Option<Batches> {
        self.yard_server.clone().map(Batches::new)
    }

    /// The resource's kind, which the document's protected resource metadata lists with it.
    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }

    /// The resource's path on its origin, which may end in a query.
    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    /// Whether the resource lies on the second port, which stands for another origin.
    pub(crate) fn lies_elsewhere(&self) -> bool {
        self.elsewhere
    }

    /// Whether the resource can be listed: it has a kind, and its metadata does not lie where the
    /// document's protected resource metadata lies on either origin.
    fn listable(&self) -> bool {
        !self.kind.is_empty() && well_known(&self.path) != well_known(RESOURCE)
    }

    /// Whether the resource can be listed beside `listed`: of another kind, and with its metadata
    /// at another address on its origin.
    fn apart_from(&self, listed: &Companion) -> bool {
        self.kind != listed.kind && self.metadata_at() != listed.metadata_at()
    }

    /// Where the resource's protected resource metadata lies: whether on the second port, and at
    /// which path and query there.
    fn metadata_at(&self) -> (bool, String) {
        (self.elsewhere, well_known(&self.path))
    }

    /// The resource's protected resource metadata as its scenario serves it, named
    /// `identifier` under `issuer`, the simulator's `origin` serving it.
    pub(crate) fn served(&self, identifier: &str, issuer: &str, origin: &str) -> Served {
        let mut metadata = json!({
            "resource": identifier,
            "authorization_servers": [issuer],
            "scopes_supported": self.scopes,
            "bearer_methods_supported": ["header"],
        });
        match self.fault {
            None => {}
            Some(CompanionFault::UnderAnotherIssuer) => {
                metadata["authorization_servers"] = json!([format!("{issuer}/elsewhere")]);
            }
            Some(CompanionFault::Misnamed) => {
                metadata["resource"] = json!(format!("{identifier}/elsewhere"));
            }
            Some(CompanionFault::Unnamed) => metadata = without(metadata, "resource"),
            Some(CompanionFault::Scopeless) => metadata = without(metadata, "scopes_supported"),
            Some(CompanionFault::EmptyScopes) => metadata["scopes_supported"] = json!([]),
            Some(CompanionFault::Unreadable) => return Served::Unreadable,
            Some(CompanionFault::Unanswered) => return Served::Unanswered,
            Some(CompanionFault::Held) => return Served::Held,
            Some(CompanionFault::NotAnObject) => metadata = json!([metadata]),
            Some(CompanionFault::Relisting) => {
                let relisted = format!("{origin}/relisted");
                metadata[COMPANION_RESOURCES] =
                    json!([{ "resource": relisted, "kind": "relisted" }]);
            }
        }
        Served::Metadata(metadata)
    }

    /// The scopes that the resource accepts, if the metadata its scenario serves vouches for it:
    /// names it and the simulator's issuer, and lists a scope, as metadata served faithfully, or
    /// with a companion resource of its own, does where the resource lists a scope. Every other
    /// fault leaves the resource unserved; so does another origin, which its caller judges.
    pub(crate) fn vouched(&self) -> Option<Vec<String>> {
        match self.fault {
            None | Some(CompanionFault::Relisting) => {
                (!self.scopes.is_empty()).then(|| self.scopes.clone())
            }
            Some(
                CompanionFault::UnderAnotherIssuer
                | CompanionFault::Misnamed
                | CompanionFault::Unnamed
                | CompanionFault::Scopeless
                | CompanionFault::EmptyScopes
                | CompanionFault::Unreadable
                | CompanionFault::Unanswered
                | CompanionFault::Held
                | CompanionFault::NotAnObject,
            ) => None,
        }
    }
}

/// How a scenario misserves a companion resource's metadata, on whichever origin it places the
/// resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanionFault {
    /// Metadata whose `authorization_servers` names another issuer than the document's.
    UnderAnotherIssuer,
    /// Metadata whose `resource` is not the identifier listed for it.
    Misnamed,
    /// Metadata without `resource`.
    Unnamed,
    /// Metadata without `scopes_supported`, as metadata that lists no scope omits it.
    Scopeless,
    /// Metadata whose `scopes_supported` holds no scope.
    EmptyScopes,
    /// Metadata that is not found: its address is answered `404 Not Found`.
    Unreadable,
    /// Metadata that is never answered: each request for it is closed before a byte of an
    /// answer is written.
    Unanswered,
    /// Metadata that is never answered, as a stalled origin answers: each request for it is kept
    /// open without an answer until the simulator stops.
    Held,
    /// Metadata that is a JSON array, not an object.
    NotAnObject,
    /// Faithful metadata that lists a companion resource of its own.
    Relisting,
}

impl RemoteScenario {
    /// Lists `companion` after the companion resources listed before it, and serves its metadata.
    ///
    /// # Panics
    ///
    /// `companion` has no kind, or the kind of a companion resource listed before it; or its
    /// metadata would lie where the document's protected resource metadata lies on either
    /// origin, or where that of a companion resource listed before it on its origin lies.
    #[must_use]
    pub fn accompanied_by(mut self, companion: Companion) -> Self {
        assert!(
            companion.listable()
                && self
                    .companions
                    .iter()
                    .all(|listed| companion.apart_from(listed)),
            "a companion resource has a kind of its own and its metadata at an address of its \
             own: {companion:?}"
        );
        self.companions.push(companion);
        self
    }

    /// Answers the document's protected resource metadata with `raw` as the member that lists
    /// the companion resources, in place of the list they make, each `{origin}` in a string of it
    /// read as the simulator's origin. The companion resources keep their own metadata.
    #[must_use]
    pub fn listing(mut self, raw: Value) -> Self {
        self.listing = Some(raw);
        self
    }

    /// Whether the scenario places metadata, or names its protected resource, on another origin,
    /// which a second port stands for.
    pub(crate) fn places_elsewhere(&self) -> bool {
        matches!(
            self.metadata,
            Metadata::OnAnotherOrigin | Metadata::ResourceOnAnotherOrigin
        ) || self.companions.iter().any(|companion| companion.elsewhere)
    }
}

/// `metadata` without its member `name`.
fn without(mut metadata: Value, name: &str) -> Value {
    if let Value::Object(fields) = &mut metadata {
        fields.remove(name);
    }
    metadata
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::{Companion, RESOURCE, RemoteScenario};

    #[test]
    fn a_scenario_lists_a_companion_resource_only_with_a_kind_and_a_metadata_address_of_its_own() {
        let listed =
            || RemoteScenario::accepting("key").accompanied_by(Companion::new("notes", &["notes"]));
        for refused in [
            Companion::new("", &["any"]),
            Companion::new("notes", &["any"]).at("/any"),
            Companion::new("any", &["any"]).at("/notes"),
            Companion::new("any", &["any"]).at("/notes/"),
            Companion::new("documents", &["documents"]).at(RESOURCE),
            Companion::new("documents", &["documents"])
                .at(RESOURCE)
                .elsewhere(),
        ] {
            let listing = catch_unwind(|| listed().accompanied_by(refused.clone()));
            assert!(listing.is_err(), "{refused:?}");
        }
        let apart = Companion::new("any", &["any"]).at("/notes").elsewhere();
        assert_eq!(listed().accompanied_by(apart).companions.len(), 2);
    }

    #[test]
    fn a_companion_resource_lies_only_at_a_path_that_begins_with_a_slash() {
        let refused = catch_unwind(|| Companion::new("notes", &["notes"]).at("notes/all"));
        let payload = refused.expect_err("a path without a leading `/` is refused");
        let message = payload.downcast_ref::<String>().map_or("", String::as_str);
        assert!(message.contains("\"notes/all\""), "{message}");
        let placed = Companion::new("notes", &["notes"]).at("/notes/all?view=mine");
        assert_eq!(placed.path, "/notes/all?view=mine");
    }
}
