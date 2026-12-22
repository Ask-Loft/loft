//! A shell call whose `loft yard` command would write to Yard Log as another agent of the session
//! than the one that runs it: a host whose hook says which agent runs a call knows it from the one
//! the command names. Why such a call is refused is the provider's to say, in its host's words.

use super::observation::{Scene, Work};
use crate::yard::session::consult::{ActsFor, acts_for};

/// The first `loft yard` command of `work` that acts for another agent of its session than the one
/// that runs it in `scene`.
pub fn acts_for_another(work: &Work, scene: &Scene) -> Option<ActsFor> {
    let runner = scene.caller();
    let own = runner.subagent.as_ref().map(|sub| &*sub.id);
    let set = scene.provider.session_variable;
    let set = set.map(|variable| (variable, scene.session()));
    acts_for(work.commands(), set).into_iter().find(|named| {
        named.session == runner.session
            && named.host.as_ref().is_none_or(|host| *host == runner.host)
            && named.agent.as_deref() != own
    })
}
