//! The notices Yard Client keeps for a session about the other side of a split (the Feature "Tell
//! each side of a split what the other did"), in `~/.yard/notices.json`, under the first session of
//! its chain, oldest first. Each names the Assembly it tells of by its name, its key and its
//! branch, and says what happened there. A hook of the session's main agent takes them all at once,
//! and they are kept no longer; a subagent's hook leaves them kept.

use serde_json::{Value, json};
use yardlog::actor::identity::SessionKey;
use yardlog::{Agent, Time, YardLogKey};
use yardlog_store::home::{Home, HomeFile};

use super::Continuations;
use crate::yard::failure::Failure;
use crate::yard::home_json;

/// The Assembly a notice tells of.
pub struct Told<'a> {
    pub name: &'a str,
    pub key: YardLogKey,
    pub branch: &'a str,
}

/// Keeps for the session `session` the notice `text`, which tells of the Assembly `about`, at
/// `at`, after those kept for it before.
pub fn keep(
    home: &Home,
    session: &SessionKey,
    (about, text): (&Told<'_>, &str),
    at: Time,
) -> Result<(), Failure> {
    let notice = json!({
        "at": at.to_string(),
        "assembly": { "name": about.name, "key": about.key.to_string(), "branch": about.branch },
        "text": text,
    });
    home.update(HomeFile::Notices, |held| {
        let mut all = home_json::object(held.as_deref());
        let kept = all.entry(session.to_string()).or_insert_with(|| json!([]));
        if !kept.is_array() {
            *kept = json!([]);
        }
        kept.as_array_mut()?.push(notice);
        Some(home_json::ordered(&all))
    })?;
    Ok(())
}

/// Takes the notices kept for the session of `agent`, a session's main agent, oldest first, each
/// as the agent reads it; none for a subagent, whose session's notices stay kept. The session's
/// chain is read only where a notice is kept at all, and the home's lock taken only where one is
/// kept for the session.
pub fn take(home: &Home, agent: &Agent) -> Result<Vec<String>, Failure> {
    if agent.subagent.is_some() {
        return Ok(Vec::new());
    }
    let kept = home_json::object(home.read(HomeFile::Notices)?.as_deref());
    if kept.is_empty() {
        return Ok(Vec::new());
    }
    let key = Continuations::read(Some(home))?
        .identity(agent)
        .session_key();
    if !kept.contains_key(&key) {
        return Ok(Vec::new());
    }
    let mut taken = Vec::new();
    home.update(HomeFile::Notices, |held| {
        let mut all = home_json::object(held.as_deref());
        let notices = all.remove(&key)?;
        taken = notices
            .as_array()
            .map_or_else(Vec::new, |each| each.iter().filter_map(given).collect());
        Some(home_json::ordered(&all))
    })?;
    Ok(taken)
}

/// A notice kept as `notice`, as the agent reads it: the Assembly it tells of, then what it says.
fn given(notice: &Value) -> Option<String> {
    let assembly = &notice["assembly"];
    Some(format!(
        "Yard notice of the Assembly \"{}\" ({}), on `{}`: {}",
        assembly["name"].as_str()?,
        assembly["key"].as_str()?,
        assembly["branch"].as_str()?,
        notice["text"].as_str()?
    ))
}
