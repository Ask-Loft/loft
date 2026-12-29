//! The person's comment on a block that waits on them, as the page sends it (the Feature
//! "Comment on a block that waits"): `{ tree, branch, block, text }`, the block by its id or its
//! key. It is recorded for the person on the channel `page` and leaves the block waiting. No
//! command records a comment, so the answer names no command's schema: `{ outcome, revision,
//! comment, errors }` once recorded, and `{ outcome, errors }` once refused.

use serde_json::{Value, json};
use yardlog::Channel;
use yardlog_store::home::Home;

use super::sent_to_branch;
use crate::yard::commands::answer::comment::record;
use crate::yard::failure::Failure;
use crate::yard::serve::http::Response;

/// The outcome of a comment recorded.
const OUTCOME: &str = "commented";

/// Records the comment the page sent on a block of the branch the served tree is on.
pub fn comment(home: &Home, body: &[u8], port: u16) -> Response {
    let (sent, branch) = match sent_to_branch(home, body, port, failed) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let Some(block) = sent["block"].as_str() else {
        return Response::refused(400, "block", "the request names no block");
    };
    let text = sent["text"].as_str().unwrap_or_default();
    match record(&branch, block, text, Channel::Page) {
        Ok(mut fields) => {
            fields["outcome"] = json!(OUTCOME);
            fields["errors"] = json!([]);
            Response::json(200, &fields)
        }
        Err(failure) => failed(failure),
    }
}

/// The answer to a comment that was not recorded: refused, with what refused it.
fn failed(failure: Failure) -> Response {
    let (outcome, errors): (&str, Vec<Value>) = match failure {
        Failure::Usage(message) => return Response::refused(400, "usage", &message),
        Failure::Stopped(stop) => ("error", stop.errors),
        Failure::Refused { errors, .. } | Failure::Partial { errors, .. } => ("refused", errors),
    };
    Response::json(409, &json!({ "outcome": outcome, "errors": errors }))
}
