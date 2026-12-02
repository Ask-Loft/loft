//! The companion resources as the simulator serves them: the identifier the document's
//! protected resource metadata lists for each, the metadata each serves where RFC 9728 places it,
//! faithfully or with its scenario's fault, on the simulator's origin or on the second port, and
//! the scopes the authorization server accepts for each. A companion resource has no routes of
//! its own.

use serde_json::{Value, json};

use crate::http::{Request, Response};
use crate::remote::problem::refusal;
use crate::remote::{
    Companion, CompanionFault, Metadata, RESOURCE, State, WELL_KNOWN, only, well_known,
};

/// The member of a protected resource metadata document that lists the companion resources.
const COMPANION_RESOURCES: &str = "companion_resources";

impl State {
    /// The identifier of `companion`: its path on the simulator's origin, or on the second port's
    /// for a resource placed there.
    fn identifier(&self, companion: &Companion) -> String {
        let origin = match &self.elsewhere {
            Some(elsewhere) if companion.lies_elsewhere() => elsewhere,
            _ => &self.origin,
        };
        format!("{origin}{}", companion.path())
    }

    /// The identifier that the document's protected resource metadata lists for the companion
    /// resource of `kind`.
    pub(crate) fn companion_identifier(&self, kind: &str) -> Option<String> {
        self.scenario
            .companions
            .iter()
            .find(|companion| companion.kind() == kind)
            .map(|companion| self.identifier(companion))
    }

    /// The origin on which the challenge names the document's protected resource metadata: the
    /// second port's for a scenario that places it there, the simulator's otherwise.
    pub(crate) fn metadata_origin(&self) -> &str {
        match &self.elsewhere {
            Some(elsewhere) if self.scenario.metadata == Metadata::OnAnotherOrigin => elsewhere,
            _ => &self.origin,
        }
    }

    /// The address at which the challenge names the document's protected resource metadata: on
    /// the origin where it lies, where RFC 9728 places it for the protected resource, or, for a
    /// scenario that names its protected resource on another origin, at the path where that
    /// scenario serves it.
    pub(crate) fn metadata_address(&self) -> String {
        let path = self
            .path_naming_elsewhere()
            .unwrap_or_else(|| well_known(RESOURCE));
        format!("{}{path}", self.metadata_origin())
    }

    /// The path on the simulator's origin at which a scenario that names its protected resource
    /// on another origin serves the document's protected resource metadata: the well-known path,
    /// then `@` and the second port's host and port, then the protected resource's path, so that
    /// the metadata's address with the well-known path taken out names the resource on the second
    /// port's origin, the simulator's origin being its user information. Nothing for any other
    /// scenario.
    pub(crate) fn path_naming_elsewhere(&self) -> Option<String> {
        let authority = self.elsewhere.as_deref()?.strip_prefix("http://")?;
        (self.scenario.metadata == Metadata::ResourceOnAnotherOrigin)
            .then(|| format!("{WELL_KNOWN}@{authority}{RESOURCE}"))
    }

    /// Adds to `metadata`, the document's protected resource metadata, the member that lists the
    /// companion resources: the value its scenario scripts, or else an object of `resource` and
    /// `kind` for each companion resource, in the order listed. A scenario with neither adds none.
    pub(crate) fn list_companions(&self, metadata: &mut Value) {
        if let Some(raw) = &self.scenario.listing {
            metadata[COMPANION_RESOURCES] = with_origin(raw, &self.origin);
        } else if !self.scenario.companions.is_empty() {
            let listed = self.scenario.companions.iter().map(|companion| {
                json!({ "resource": self.identifier(companion), "kind": companion.kind() })
            });
            metadata[COMPANION_RESOURCES] = Value::Array(listed.collect());
        }
    }

    /// The answer on the simulator's origin to `request`, where its whole target, the path and
    /// the query, is the address of the protected resource metadata of a companion resource
    /// there; nothing elsewhere.
    pub(crate) fn companion_metadata(&mut self, request: &Request) -> Option<Response> {
        self.placed(&request.path, false)?;
        Some(self.metadata_answer(request, false))
    }

    /// The answer to `request` at the address of the protected resource metadata of the companion
    /// resource placed there, on the second port if `elsewhere`: that metadata as its scenario
    /// serves it, to a `GET`, or `not_found` where its scenario makes it unreadable; and, where
    /// its scenario leaves it unanswered, the connection closed without an answer, or, where it
    /// holds it, kept open without one.
    pub(crate) fn metadata_answer(&mut self, request: &Request, elsewhere: bool) -> Response {
        let Some(companion) = self.placed(&request.path, elsewhere) else {
            return refusal("not_found");
        };
        let unanswered = companion.fault() == Some(CompanionFault::Unanswered);
        let withheld = companion.fault() == Some(CompanionFault::Held);
        let answer = match self.served(companion) {
            Some(metadata) => only("GET", request, || Response::json(200, &metadata)),
            None => refusal("not_found"),
        };
        self.answer_lost |= unanswered;
        self.answer_withheld |= withheld;
        answer
    }

    /// The scopes that `resource` accepts, if it is a companion resource on the simulator's
    /// origin whose metadata names it, lists the simulator's issuer and lists a scope: those its
    /// metadata lists in `scopes_supported`.
    pub(crate) fn companion_scopes(&self, resource: &str) -> Option<Vec<String>> {
        let companions = self.scenario.companions.iter();
        companions
            .filter(|companion| {
                !companion.lies_elsewhere() && self.identifier(companion) == resource
            })
            .find_map(Companion::vouched)
    }

    /// The companion resource whose protected resource metadata lies at `target` on the second
    /// port, if `elsewhere`, or on the simulator's origin otherwise.
    fn placed(&self, target: &str, elsewhere: bool) -> Option<&Companion> {
        self.scenario.companions.iter().find(|companion| {
            companion.lies_elsewhere() == elsewhere && target == well_known(companion.path())
        })
    }

    /// The protected resource metadata of `companion` as its scenario serves it, or nothing for
    /// metadata it makes unreadable.
    fn served(&self, companion: &Companion) -> Option<Value> {
        let identifier = self.identifier(companion);
        let issuer = self.issuer();
        let mut metadata = json!({
            "resource": identifier,
            "authorization_servers": [issuer],
            "scopes_supported": companion.scopes(),
            "bearer_methods_supported": ["header"],
        });
        match companion.fault() {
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
            Some(
                CompanionFault::Unreadable | CompanionFault::Unanswered | CompanionFault::Held,
            ) => return None,
            Some(CompanionFault::NotAnObject) => metadata = json!([metadata]),
            Some(CompanionFault::Relisting) => {
                let relisted = format!("{}/relisted", self.origin);
                metadata[COMPANION_RESOURCES] =
                    json!([{ "resource": relisted, "kind": "relisted" }]);
            }
        }
        Some(metadata)
    }
}

/// `metadata` without its member `name`.
fn without(mut metadata: Value, name: &str) -> Value {
    if let Value::Object(fields) = &mut metadata {
        fields.remove(name);
    }
    metadata
}

/// `value` with each `{origin}` in a string it holds read as `origin`.
fn with_origin(value: &Value, origin: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("{origin}", origin)),
        Value::Array(items) => items.iter().map(|item| with_origin(item, origin)).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, item)| (name.clone(), with_origin(item, origin)))
                .collect(),
        ),
        other => other.clone(),
    }
}
