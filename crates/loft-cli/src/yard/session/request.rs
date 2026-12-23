//! What ends the waiting of a session where `loft.yard` is `request` (the Feature "Wait until a
//! session asks for Yard"): that it asked, kept in `~/.yard/asked.json` by the first session of
//! its chain, so that the session that continues it after `/clear` or a resume is served too;
//! that it wrote Yard Log, in any worktree; that an agent of a session that is served launched it
//! through T3 Code; or that its branch holds an Assembly under way. And
//! how the words of a prompt name what asks.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::{Agent, Time};
use yardlog_store::home::{Home, HomeFile};

use super::delegates;
use super::guard::root_at;
use crate::yard::caller::Continuations;
use crate::yard::failure::Failure;
use crate::yard::home_json;

/// How long a session that asked is kept, in seconds: 90 days, after which the next session that
/// asks drops it.
const KEPT: u64 = 90 * 24 * 60 * 60;

/// Records that the session of `agent` asked for Yard at `at`, where it is not recorded yet.
pub fn record(home: &Home, agent: &Agent, at: Time) -> Result<(), Failure> {
    let session = Continuations::read(Some(home))?
        .identity(agent)
        .session_key();
    home.update(HomeFile::Asked, |held| {
        let mut asked = home_json::object(held.as_deref());
        if asked.contains_key(&session) {
            return None;
        }
        asked.retain(|_, since| is_kept(since, at));
        asked.insert(session, json!(at.to_string()));
        Some(home_json::ordered(&asked))
    })?;
    Ok(())
}

/// Whether a session that asked at `since` is still kept at `now`; one whose time does not read
/// is not.
fn is_kept(since: &Value, now: Time) -> bool {
    home_json::time(since)
        .is_some_and(|since| now.unix_seconds().saturating_sub(since.unix_seconds()) <= KEPT)
}

/// Whether the session of `agent`, or one it continues, asked for Yard, wrote Yard Log or is linked
/// to a launcher; read from `~/.yard/` alone.
pub fn chose(agent: &Agent) -> bool {
    let Some(home) = Home::from_env() else {
        return false;
    };
    let Ok(continuations) = Continuations::read(Some(&home)) else {
        return false;
    };
    let session = continuations.identity(agent).session_key();
    [HomeFile::Asked, HomeFile::SessionTrees]
        .into_iter()
        .any(|file| {
            home.read(file)
                .is_ok_and(|held| home_json::object(held.as_deref()).contains_key(&session))
        })
        || delegates::is_launched(&home, agent)
}

/// What an agent is told as its session starts while Yard Client waits: that it does, until the
/// person asks with `asked_by`, in the words of the agent's host.
pub fn waiting(asked_by: &str) -> String {
    format!(
        "Yard Client waits in this repository until the person asks for it with {asked_by}. Until then, work as you would without it: keep no Yard Log, and do not load the `yard` skill."
    )
}

/// Whether the branch checked out at `dir` holds an Assembly that has neither shipped nor been
/// dropped.
pub fn assembly_under_way(dir: &Path) -> bool {
    // An Assembly that was dropped, or whose merge was recorded, closed its Yard Log.
    root_at(dir).is_some_and(|(branch, root)| {
        root.assembly.is_some()
            && root.closed.is_none()
            && !branch.base_holds(&root.base).unwrap_or(false)
    })
}

/// Whether `text` opens with the command or skill `name`, and not with a longer one.
pub fn opens_with(text: &str, name: &str) -> bool {
    text.trim_start().strip_prefix(name).is_some_and(ends_name)
}

/// Whether `text` names the command or skill `name` anywhere, and not only a longer one.
pub fn names(text: &str, name: &str) -> bool {
    text.match_indices(name)
        .any(|(at, _)| ends_name(&text[at + name.len()..]))
}

/// Whether the name before `rest` ends there: what follows it is no part of a longer name.
fn ends_name(rest: &str) -> bool {
    let next = rest.chars().next();
    next.is_none_or(|next| !(next.is_alphanumeric() || matches!(next, '-' | '_' | ':')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_hooks_that_record_one_session_s_asking_keep_the_time_of_the_first() {
        let home = std::env::temp_dir().join(format!("loft-asked-{}", uuid::Uuid::new_v4()));
        let (home, session) = (Home::at(&home), Agent::main("s1"));
        let asked_at = |seconds| {
            let at = Time::from_unix_seconds(seconds).unwrap();
            assert!(record(&home, &session, at).is_ok());
            home.read(HomeFile::Asked).unwrap().unwrap()
        };
        assert_eq!(asked_at(60), asked_at(120));
        std::fs::remove_dir_all(home.dir()).unwrap();
    }

    #[test]
    fn a_text_opens_with_a_name_only_where_the_name_ends_there() {
        for text in [
            "/loft:yard",
            "  /loft:yard the shelf",
            "/loft:yard\nthe shelf",
        ] {
            assert!(opens_with(text, "/loft:yard"), "{text}");
        }
        for text in [
            "/loft:yard-page",
            "/loft:yards",
            "/loft:yard:x",
            "use /loft:yard",
        ] {
            assert!(!opens_with(text, "/loft:yard"), "{text}");
        }
    }

    #[test]
    fn a_text_names_a_skill_anywhere_but_not_where_only_a_longer_name_stands() {
        for text in [
            "$loft:yard",
            "Build it with $loft:yard.",
            "$loft:yard-page, $loft:yard",
        ] {
            assert!(names(text, "$loft:yard"), "{text}");
        }
        for text in ["$loft:yard-page", "$loft:yards", "loft:yard"] {
            assert!(!names(text, "$loft:yard"), "{text}");
        }
    }
}
