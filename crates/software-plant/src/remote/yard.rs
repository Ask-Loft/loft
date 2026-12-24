//! The Yard Server simulators that a scenario puts behind its companion resources, as a
//! deployment that serves both from one origin does. Each answers every request under its
//! resource's address as a Yard Server simulator of its own does, and admits the access tokens
//! that the remote issued for that resource in place of a fixed one.

use std::collections::HashMap;

use serde_json::Value;

use super::{Remote, RemoteScenario, State, lock};
use crate::http::{Answer, Request};
use crate::yard_server::Batches;

/// The Yard Server simulator behind each companion resource that has one, by the resource's kind.
pub(super) type YardServers = HashMap<String, Batches>;

/// The Yard Server simulators that `scenario` puts behind its companion resources.
pub(super) fn behind(scenario: &RemoteScenario) -> YardServers {
    let companions = scenario.companions.iter();
    companions
        .filter_map(|companion| Some((companion.kind().to_owned(), companion.yard_server()?)))
        .collect()
}

impl State {
    /// The answer of the Yard Server simulator that `request` reaches on the second port, if
    /// `elsewhere`, or on the simulator's origin otherwise: the one behind the companion resource
    /// whose address the request's path is, or lies under.
    pub(super) fn yard_server(&self, request: &Request, elsewhere: bool) -> Option<Answer> {
        let companions = self.scenario.companions.iter();
        companions
            .filter(|companion| companion.lies_elsewhere() == elsewhere)
            .find_map(|companion| {
                let batches = self.yard_servers.get(companion.kind())?;
                let path = request.path.strip_prefix(companion.path())?;
                if !path.is_empty() && !path.starts_with('/') {
                    return None;
                }
                let resource = self.identifier(companion);
                let admitted = request
                    .bearer()
                    .is_some_and(|token| self.auth.admits_at(&resource, token));
                Some(batches.answer(request, path, admitted))
            })
    }
}

impl Remote {
    /// The records that the Yard Server simulator behind the companion resource of `kind` holds,
    /// one for each version, in the order it first received them.
    ///
    /// # Panics
    ///
    /// The scenario puts no Yard Server simulator behind a companion resource of `kind`.
    #[must_use]
    pub fn records(&self, kind: &str) -> Vec<Value> {
        let state = lock(&self.state);
        let batches = state.yard_servers.get(kind).unwrap_or_else(|| {
            panic!("the scenario puts no Yard Server simulator behind the kind {kind}")
        });
        batches.records()
    }
}
