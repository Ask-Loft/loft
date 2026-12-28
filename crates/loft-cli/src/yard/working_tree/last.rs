//! An Assembly's last session (the Feature "Tell each side of a split what the other did"): the
//! latest session, by its main agent's last write of Yard Log in the Assembly's worktree, whose main
//! agent's working stage lies in the Assembly's Yard Log. A session counts as the first session of
//! its chain, as every record of `~/.yard/` keeps it. One whose main agent wrote there while its
//! working stage lay in another Yard Log, as a sub-assembly's agent records its merge in its main,
//! is not the Assembly's, nor is one whose main agent has no working stage left; and the main's
//! agent is not a sub-assembly's for having started it, since a start records no write of it in the
//! sub-assembly's worktree. An Assembly no such session wrote in has none.

use std::path::{Path, PathBuf};

use serde_json::Value;
use yardlog::actor::identity::SessionKey;
use yardlog::{Agent, Time};
use yardlog_store::home::{Home, HomeFile};

use super::{are_together, order_of, recorded, working};
use crate::yard::caller::Continuations;
use crate::yard::caller::notices::{self, Told};
use crate::yard::failure::Failure;
use crate::yard::home_json;

/// The last session of the Assembly whose worktree is `tree`, by its key as `~/.yard/` keeps it.
pub fn session(home: &Home, tree: &Path) -> Result<Option<SessionKey>, Failure> {
    let all = recorded(home)?;
    let dirs = home_json::object(home.read(HomeFile::SessionDirs)?.as_deref());
    let at = tree.display().to_string();
    let mut wrote: Vec<(u64, &String)> = (all.iter())
        .filter_map(|(session, trees)| Some((order_of(&trees[&at]["main"])?, session)))
        .collect();
    wrote.sort_unstable_by(|one, other| other.cmp(one));
    for (_, session) in wrote {
        let key = SessionKey::parse(session);
        let agent = Agent::main_in(key.host(), key.session());
        let dir = (dirs.get(session).and_then(Value::as_str))
            .map_or_else(|| tree.to_owned(), PathBuf::from);
        if working(home, &agent, &dir)?.is_some_and(|working| are_together(&working, tree)) {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

/// Keeps the notice `text`, where there is one, which tells of the Assembly `about`, for the last
/// session of the Assembly whose worktree is `tree`, at `at`; none where the Assembly has no last
/// session, or it is the session of `recorder`, whose command recorded what the notice tells, or
/// `~/.yard/` cannot be reached. A notice that cannot be kept leaves the record it tells of
/// standing. It answers whether the last session is the recorder's.
pub fn tell(
    tree: &Path,
    (about, text): (&Told<'_>, Option<&str>),
    recorder: Option<&Agent>,
    at: Time,
) -> bool {
    let Some(home) = Home::from_env() else {
        return false;
    };
    let Ok(Some(last)) = session(&home, tree) else {
        return false;
    };
    if recorder.is_some_and(|recorder| is_of(&home, recorder, &last)) {
        return true;
    }
    if let Some(text) = text {
        let _ = notices::keep(&home, &last, (about, text), at);
    }
    false
}

/// Whether `agent` runs in the session `session`, or one that continues it.
fn is_of(home: &Home, agent: &Agent, session: &SessionKey) -> bool {
    Continuations::read(Some(home))
        .is_ok_and(|known| known.identity(agent).session_key() == session.to_string())
}
