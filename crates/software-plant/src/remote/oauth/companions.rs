//! The companion resources as the simulator serves them: the identifier the document's
//! protected resource metadata lists for each, the metadata each serves where RFC 9728 places it,
//! faithfully or with its scenario's fault, on the simulator's origin or on the second port, and
//! the scopes the authorization server accepts for each. What lies under a companion resource's
//! own address is no part of this: nothing, or the Yard Server simulator that `remote::yard`
//! serves there.

use serde_json::{Value, json};

use crate::http::problem::refusal;
use crate::http::{Request, Response};
use crate::remote::scenario::{COMPANION_RESOURCES, Served};
use crate::remote::wire::well_known;
use crate::remote::{Companion, State, only};

impl State {
    /// The identifier of `companion`: its path on the simulator's origin, or on the second port's
    /// for a resource placed there.
    pub(crate) fn identifier(&self, companion: &Companion) -> String {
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
    pub(super) fn metadata_answer(&mut self, request: &Request, elsewhere: bool) -> Response {
        let Some(companion) = self.placed(&request.path, elsewhere) else {
            return refusal("not_found");
        };
        let served = companion.served(&self.identifier(companion), &self.issuer(), &self.origin);
        match served {
            Served::Metadata(metadata) => only("GET", request, || Response::json(200, &metadata)),
            Served::Unreadable => refusal("not_found"),
            Served::Unanswered => {
                self.answer_lost = true;
                refusal("not_found")
            }
            Served::Held => {
                self.answer_withheld = true;
                refusal("not_found")
            }
        }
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
