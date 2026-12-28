//! The person's pause, resume and return of an Assembly as the page sends them (the Features
//! "Stop and resume an Assembly" and "Send an Assembly back"): `{ tree, branch, reason }`, and
//! for a return `to`, the station it goes back to. Each is recorded for the person, by git's
//! `user.name` and `user.email`, on the channel `page`, with no agent recording it, through the
//! same rules as the commands an agent runs for the person in the chat. None of them starts an
//! agent: one carries on once a session prompts it.

use serde_json::Value;
use yardlog::Channel;
use yardlog_store::home::Home;

use super::{answer_failure, sent_to_branch};
use crate::json;
use crate::yard::commands::assembly::{back, hold};
use crate::yard::serve::http::Response;

/// What the page asks of an Assembly.
#[derive(Clone, Copy)]
pub enum Asked {
    Pause,
    Resume,
    Back,
}

impl Asked {
    const fn schema(self) -> &'static str {
        match self {
            Self::Pause => hold::Deed::Pause.schema(),
            Self::Resume => hold::Deed::Resume.schema(),
            Self::Back => back::SCHEMA,
        }
    }
}

/// Records what the page asked of the Assembly of the branch the served tree is on.
pub fn act(home: &Home, asked: Asked, body: &[u8], port: u16) -> Response {
    let schema = asked.schema();
    let failed = |failure| answer_failure(failure, schema);
    let (sent, branch) = match sent_to_branch(home, body, port, failed) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let reason = sent["reason"].as_str().map(ToOwned::to_owned);
    let on_page = (Channel::Page, None);
    let recorded = match asked {
        Asked::Pause => hold::record(&branch, hold::Deed::Pause, reason, on_page)
            .map(|fields| (hold::Deed::Pause.outcome(), fields)),
        Asked::Resume => hold::record(&branch, hold::Deed::Resume, None, on_page)
            .map(|fields| (hold::Deed::Resume.outcome(), fields)),
        Asked::Back => {
            let Some(to) = sent["to"].as_str().map(ToOwned::to_owned) else {
                return Response::refused(400, "to", "the request names no station to go back to");
            };
            back::record(&branch, to, reason, on_page).map(|fields| (back::OUTCOME, fields))
        }
    };
    match recorded {
        Ok((outcome, fields)) => Response::json(
            200,
            &json::result(schema, outcome, fields, Vec::<Value>::new()),
        ),
        Err(failure) => answer_failure(failure, schema),
    }
}
