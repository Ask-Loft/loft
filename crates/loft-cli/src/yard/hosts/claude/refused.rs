//! The notice a prompt brings the main agent while a Yard Server waits for a new sign-in: the
//! flush runs in the background, where nobody sees it fail, so the agent is asked to tell the
//! person. A session is told of each refused sign-in once, as its activity keeps ([`Session`]).

use serde_json::Value;
use yardlog_store::home::Home;

use super::hook::Hook;
use super::legacy;
use super::session::Session;
use super::store::{ACTIVITY, Store};
use crate::connect::remote::KEPT_LOGIN;
use crate::connect::remote::signins::Companion;
use crate::escaped::Escaped;
use crate::yard::connected::flush::awaiting::{Awaiting, awaiting};
use crate::yard::hosts::hook_replies::context;

/// Claude Code's output for the main agent's prompt `hook` where a Yard Server waits for a new
/// sign-in that the session was not told of: none where the session's activity cannot keep that it
/// is told now, since every later prompt would tell it again.
pub fn notice(hook: &Hook) -> Option<Value> {
    if hook.event() != "UserPromptSubmit" || hook.is_subagent() {
        return None;
    }
    let mut waiting = awaiting(&Home::from_env()?);
    if waiting.is_empty() {
        return None;
    }
    let store = Store::of_home()?;
    let path = store.of_session(ACTIVITY, hook.session());
    let seen: Session = Store::peek_at(&path);
    keep_new(&mut waiting, |sign_in| !seen.told_of(sign_in));
    if waiting.is_empty() {
        return None;
    }
    // What was kept before would be lost behind an activity begun here.
    legacy::carry(&store, hook.session(), &path).ok()?;
    let told = store.change(&path, |session: &mut Session| {
        keep_new(&mut waiting, |sign_in| session.tell_of(sign_in));
    });
    told.ok()?;
    let notices: Vec<String> = waiting.iter().map(words).collect();
    (!notices.is_empty()).then(|| context(hook.event(), &notices.join("\n\n")))
}

/// Leaves in `waiting` the refused sign-ins that are `new`, and the addresses that have one.
fn keep_new(waiting: &mut Vec<Awaiting>, mut new: impl FnMut(&Companion) -> bool) {
    for one in &mut *waiting {
        one.refused.retain(&mut new);
    }
    waiting.retain(|one| !one.refused.is_empty());
}

/// The notice for one Yard Server. Its address and the remotes', which a server and a manifest
/// gave, are written escaped.
fn words(waiting: &Awaiting) -> String {
    let remotes: Vec<String> = waiting
        .refused
        .iter()
        .map(|sign_in| format!("`{}`", Escaped(&sign_in.remote)))
        .collect();
    let refused = match remotes.as_slice() {
        [one] => format!("the sign-in to {one} was"),
        [first @ .., last] => format!("the sign-ins to {} and {last} were", first.join(", ")),
        [] => String::new(),
    };
    format!(
        "Yard Log no longer reaches Yard Server at `{}`: {refused} refused. What was written waits \
         on this machine and is sent once the person has signed in again: {KEPT_LOGIN} signs in \
         again. Tell the person.",
        Escaped(&waiting.endpoint)
    )
}

#[cfg(test)]
mod tests {
    use super::{Awaiting, Companion, words};
    use crate::escaped::{ESCAPED, HOSTILE, shown};

    /// The notice for the Yard Server at `endpoint`, whose sign-ins to `remotes` were refused.
    fn told(endpoint: &str, remotes: &[&str]) -> String {
        let refused = remotes.iter().map(|remote| Companion {
            remote: (*remote).to_owned(),
            resource: endpoint.to_owned(),
            client: format!("client of {remote}"),
        });
        words(&Awaiting {
            endpoint: endpoint.to_owned(),
            refused: refused.collect(),
        })
    }

    #[test]
    fn a_notice_names_one_two_or_three_refused_sign_ins_in_a_sentence() {
        for (remotes, named) in [
            (&["a"][..], "the sign-in to `a` was"),
            (&["a", "b"], "the sign-ins to `a` and `b` were"),
            (&["a", "b", "c"], "the sign-ins to `a`, `b` and `c` were"),
        ] {
            let expected = format!(
                "Yard Log no longer reaches Yard Server at `https://yard.example`: {named} \
                 refused. What was written waits on this machine and is sent once the person has \
                 signed in again: `loft remote login`, run in the repository connected to that \
                 remote, or `loft interface login <handle>` for another document's remote, signs \
                 in again. Tell the person."
            );
            assert_eq!(told("https://yard.example", remotes), expected);
        }
    }

    #[test]
    fn the_address_and_the_remotes_are_written_escaped_in_a_notice() {
        let told = told(HOSTILE, &[HOSTILE, HOSTILE]);
        assert!(shown(&told), "{told:?}");
        assert_eq!(told.matches(ESCAPED).count(), 3, "{told}");
    }
}
