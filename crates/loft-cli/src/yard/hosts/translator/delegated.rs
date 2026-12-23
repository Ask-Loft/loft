//! A T3 delegate across the hooks of the two sessions it spans (the Feature "Link a T3 delegate to
//! its launcher"): a call of `delegate_task` that nothing refuses keeps a launch, one that failed
//! forgets it, and the first prompt of the session it starts links that session to the launcher.

use yardlog::Agent;
use yardlog_store::home::Home;

use super::observation::{Actor, Moment, Observation, Scene};
use crate::yard::now;
use crate::yard::session::delegates::{self, Prompt};
use crate::yard::session::uses_loft::Acts;

impl Scene {
    /// What Yard Client does for the actor once its `prompt`, which starts a turn, is heard, and
    /// whether it serves by it a session that waited until now: a main agent's session is linked to
    /// the agent whose launch the prompt holds. `prompted` says whether the adapter heard an earlier
    /// prompt of the session.
    pub fn heard(&self, prompt: Option<&str>, prompted: impl FnOnce() -> bool) -> (Acts, bool) {
        let acts = self.acts();
        let prompt = prompt.filter(|_| matches!(self.actor(), Actor::Main));
        let Some(prompt) = prompt.and_then(Prompt::read) else {
            return (acts, false);
        };
        let served = matches!(acts, Acts::On(_));
        self.link(&prompt, served, prompted());
        if served {
            return (acts, false);
        }
        // Asked again whoever linked it: a host may run two hooks of one prompt at once.
        let acts = self.acts();
        let begins = matches!(acts, Acts::On(_));
        (acts, begins)
    }

    /// Links the session by `prompt`, where it does. A link that cannot be kept leaves it as it was.
    fn link(&self, prompt: &Prompt, served: bool, prompted: bool) {
        if let Some((home, at)) = Home::from_env().zip(now().ok()) {
            let _ = delegates::link(&home, &self.main(), (prompt, at), (served, prompted));
        }
    }
}

/// Keeps the launch the call that `observation` starts makes, where nothing `refused` it, or
/// forgets the one whose call it tells failed. The launcher is the `agent` that acts, or where the host
/// leaves that open, the one its own words name.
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
            if tool.name().is_some_and(delegates::launches)
                && let Some(call) = tool.call()
            {
                let _ = delegates::forget(&home, &agent(), call);
            }
        }
        _ => {}
    }
}
