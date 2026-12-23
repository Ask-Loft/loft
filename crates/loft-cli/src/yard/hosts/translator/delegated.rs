//! A T3 delegate across the hooks of the two sessions it spans (the Feature "Link a T3 delegate to
//! its launcher"): a call of `delegate_task` that nothing refuses keeps a launch, one that failed
//! forgets it, and the first prompt of the session it starts links that session to the launcher.

use std::path::Path;

use yardlog::Agent;
use yardlog_store::home::Home;

use super::observation::{Actor, Moment, Observation, Scene};
use crate::yard::caller::delegates::{self, Takes};
use crate::yard::now;
use crate::yard::session::uses_loft::{self, Acts};
use crate::yard::working_tree;

impl Scene {
    /// What Yard Client does for the actor once its `prompt`, which starts a turn, is heard, and
    /// whether it serves by it a session that waited until now: a main agent's session is linked to
    /// the agent whose launch the prompt holds. `prompted` says whether the adapter heard an earlier
    /// prompt of the session.
    pub fn heard(&self, prompt: Option<&str>, prompted: impl FnOnce() -> bool) -> (Acts, bool) {
        let acts = self.acts();
        let Some(prompt) = prompt.filter(|_| matches!(self.actor(), Actor::Main)) else {
            return (acts, false);
        };
        // A link that cannot be kept leaves the session as it was.
        let real = self.real_dir();
        let linked = Home::from_env().zip(now().ok()).is_some_and(|(home, at)| {
            let near = |from: &Path| working_tree::are_together(Path::new(&real), from);
            let takes = match &acts {
                Acts::On(_) => Takes::Any,
                Acts::Waits(_) => Takes::Launch,
                // Only its launcher's work can have such a session served, and only where the
                // launch was made: in one worktree with it, or in the same directory.
                Acts::Off => Takes::LaunchFrom(&near),
            };
            let linked = delegates::link(&home, &self.main(), (prompt, at), (takes, prompted));
            matches!(linked, Ok(true))
        });
        if !linked {
            return (acts, false);
        }
        // A host may run two hooks of one prompt at once, so that the other linked the session
        // before this one asked: it waited until then where its tree alone would have it wait.
        if matches!(acts, Acts::On(_)) {
            let waited = matches!(uses_loft::of(Path::new(self.dir()), None), Acts::Waits(_));
            return (acts, waited);
        }
        let acts = self.acts();
        let begins = matches!(acts, Acts::On(_));
        (acts, begins)
    }
}

/// Keeps the launch the call that `observation` starts makes, where nothing `refused` it, or
/// forgets the one whose call it tells failed. The launcher is the `agent` that acts, or where the
/// host leaves that open, the one its own words name.
pub(super) fn follow(observation: &Observation, agent: Option<&Agent>, refused: bool) {
    let Some(home) = Home::from_env() else {
        return;
    };
    let scene = observation.scene;
    let agent = || agent.cloned().unwrap_or_else(|| scene.caller());
    // A launch that cannot be kept or forgotten changes nothing of the call.
    match &observation.moment {
        Moment::ToolStart(tool, _) if !refused => {
            if let (Some(launch), Ok(at)) = (observation.launch.clone(), now()) {
                let (launcher, dir) = (agent(), scene.real_dir());
                let _ = delegates::keep(&home, (&launcher, &dir, tool.call()), launch, at);
            }
        }
        Moment::ToolEnd(tool, ended) if ended.failed == Some(true) => {
            if let Some(call) = tool.name().zip(tool.call()) {
                let _ = delegates::forget(&home, &agent(), call);
            }
        }
        _ => {}
    }
}
