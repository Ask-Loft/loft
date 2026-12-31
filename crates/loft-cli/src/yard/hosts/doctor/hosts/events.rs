//! Whether the events of the Claude Code session `--session` names are recorded, by what the page
//! server keeps of them from the beats of the session's Loft mod.

use yardlog::actor::act::CLAUDE_CODE;
use yardlog::actor::identity::session_key;
use yardlog_store::home::Home;

use super::Report;
use crate::yard::now;
use crate::yard::page::sessions::{last_heard, stopped, unposted};

/// The check of the session's events.
const EVENTS: &str = "claude-events";

pub(super) fn inspect(report: &mut Report, session: Option<&str>) {
    let Some(session) = session else {
        let how = "--session <ID> names the Claude Code session whose events that are not \
                   recorded are reported.";
        report.note(EVENTS, "unchecked", how);
        return;
    };
    let key = session_key(CLAUDE_CODE, session);
    let read = Home::from_env().and_then(|home| {
        let kept = unposted::all(&home).ok()?;
        Some((kept, last_heard(&home, &key).ok()?, now().ok()?))
    });
    let Some((kept, last, now)) = read else {
        report.unknown(EVENTS);
        return;
    };
    let told = kept.into_iter().find(|(each, _)| each.to_string() == key);
    let Some((_, told)) = told else {
        let none = "The page server keeps nothing of events of the session that are not recorded. \
                    A Loft mod that reaches no page server tells of its events in the session \
                    alone.";
        report.note(EVENTS, "none-told", none);
        return;
    };
    let unposted::Unposted {
        events,
        requests,
        since,
        reason,
    } = told;
    let numbers = format!("{events} (model requests: {requests}), since {since}: {reason}");
    if stopped(last, now) {
        let what = "Events lost with the session, which has stopped";
        report.note(EVENTS, "lost", format!("{what}: {numbers}"));
    } else {
        let what = "Events of the session that are not recorded, which its Loft mod goes on \
                    trying to post";
        report.fault(EVENTS, "unrecorded", format!("{what}: {numbers}"));
    }
}
