//! Which callers of the Agents Window the commands of `loft yard` act for, and which sessions such a
//! caller may continue, by the starts and the ends their own hooks recorded. A start tells the
//! agent its id, so this tells a mistaken id from the agent's own. It does not prove who runs the
//! command.

use super::DESKTOP;
use super::session::{Lifetime, Session};
use crate::yard::caller::Continuations;
use crate::yard::failure::Failure;

/// Why no command acts for a caller. These words and the next are the same for every id, and give
/// none back to try.
const UNRECORDED: &str = "the caller has no recorded start in the foreground, so Yard cannot act \
    for it. Do not run another Yard command or try another ID. Ask the person to check that \
    `sessionStart` ran in the client's Execution Log, then to start a new conversation in the \
    Agents Window";

/// Why no command acts for a caller whose own start is recorded.
const MISLED: &str = "Yard has a record that the caller continues a session with no recorded start \
    in the foreground, so Yard cannot act for it. Do not run another Yard command or try another \
    ID. Ask the person to start a new conversation in the Agents Window";

/// Why a session is not recorded as continued.
const NOT_ENDED: &str = "`--from` names no session that Yard recorded as started in the foreground \
    and ended, so the caller cannot continue it. Do not try another ID. Go on as a session of \
    your own";

/// Admits `session` as a caller where a start placed its main agent and its conversation is neither
/// over nor another agent's now. Each session it is recorded to continue must have had a start of
/// its own, since the caller acts as the first of them.
pub fn admit(session: &str) -> Result<(), Failure> {
    if lifetime(session) != Some(Lifetime::Runs) {
        return Err(refused(UNRECORDED));
    }
    let known = continues_known(session)?;
    known.then_some(()).ok_or_else(|| refused(MISLED))
}

/// Admits `session` as one that another may continue: where its start was recorded, and then its end.
pub fn admit_continued(session: &str) -> Result<(), Failure> {
    let over = lifetime(session) == Some(Lifetime::Ended) && continues_known(session)?;
    over.then_some(()).ok_or_else(|| refused(NOT_ENDED))
}

/// Whether each session that `session` is recorded to continue had a start in the foreground.
fn continues_known(session: &str) -> Result<bool, Failure> {
    let earlier = Continuations::from_env()?.chain(DESKTOP, session);
    Ok(earlier.iter().all(|earlier| lifetime(earlier).is_some()))
}

fn lifetime(session: &str) -> Option<Lifetime> {
    Session::of(DESKTOP, session).lifetime()
}

/// `home` is the schemas' word for what the Yard home could not give.
fn refused(why: &str) -> Failure {
    Failure::one("home", why)
}
