//! `loft yard page` (the Give the Yard page's address Feature): the address of the branch's Yard
//! Log on the page, with a line on what the page shows, which an agent host with no command of its
//! own for the page relays; or that a running page server does not serve the tree yet, or that
//! none runs. It writes no file of the tree.

use std::path::Path;

use serde_json::{Value, json};
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::yard::args::PageArgs;
use crate::yard::branch::Branch;
use crate::yard::failure::Failure;
use crate::yard::page;
use crate::yard::working_tree::{Follows, target};

const SCHEMA: &str = "loft-yard-page/2";

pub fn run(root: &Path, args: &PageArgs) -> Finished {
    let as_json = args.output.json();
    let mut fields = match document(root, args) {
        Ok(fields) => fields,
        Err(failure) => return failure.finish(SCHEMA, as_json),
    };
    let url = fields["page"]["url"].as_str().map(ToOwned::to_owned);
    // A page server that runs but does not serve the tree, as where a run may not write the home
    // to add it, is named by its own port.
    let running = if url.is_none() {
        Home::from_env()
            .and_then(|home| page::running(&home).ok().flatten())
            .map(|server| server.port)
    } else {
        None
    };
    if let Some(port) = running {
        fields["page"]["port"] = json!(port);
    }
    let outcome = if url.is_some() { "page" } else { "unavailable" };
    if as_json {
        json::print(&json::result(SCHEMA, outcome, fields, Vec::new()));
    } else {
        let branch = fields["branch"].as_str().unwrap_or_default();
        for line in words(branch, url.as_deref(), running) {
            outln!("{line}");
        }
    }
    if url.is_some() {
        Finished::success(outcome)
    } else {
        Finished::failure(outcome)
    }
}

/// Where the command's tree is, with the page's address for its branch.
fn document(root: &Path, args: &PageArgs) -> Result<Value, Failure> {
    let dir = target(root, args.tree.as_deref(), None, Follows::Directory)?;
    let branch = Branch::locate(&dir, args.beyond.clone())?;
    let mut fields = branch.located();
    let budget = super::Budget::new();
    let reason = match super::ensure(args.beyond.port, false, &budget) {
        Ok(Some(server)) => {
            let home = Home::from_env().ok_or_else(Failure::no_home)?;
            let port = server["port"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .unwrap_or(args.beyond.port);
            let request = json!({"tree":fields["tree"]});
            match page::post::deliver(&home, port, "/api/register", &request, budget.left()) {
                page::post::Delivery::Answered(status, bytes) => {
                    let registered: Value = serde_json::from_slice(&bytes).unwrap_or_default();
                    fields["page"] = if status == 200
                        && (registered["tree"] == fields["tree"]
                            || registered["spelled"] == fields["tree"])
                    {
                        branch.page()
                    } else {
                        json!({"available":false,"port":port})
                    };
                    return Ok(fields);
                }
                _ => "The page server stopped responding. Run `loft yard doctor`.".to_owned(),
            }
        }
        Ok(None) => "Yard was deliberately stopped. Run `loft yard start` to resume.".to_owned(),
        Err(error @ Failure::Usage(_)) => return Err(error),
        Err(Failure::Stopped(stop)) => {
            let message = stop.lines.join(" ");
            if message.contains("loft yard doctor") {
                message
            } else {
                format!("{message} Run `loft yard doctor`.")
            }
        }
        Err(_) => "Yard could not start. Run `loft yard doctor`.".to_owned(),
    };
    fields["page"] = json!({"available":false,"port":args.beyond.port});
    Err(Failure::Partial {
        outcome: "unavailable",
        fields,
        errors: vec![crate::yard::failure::error("port", &reason)],
    })
}

/// The words for a person: the address and what the page shows; or that the page server on the
/// port `running` names does not serve the tree yet; or that no page server runs.
fn words(branch: &str, url: Option<&str>, running: Option<u16>) -> Vec<String> {
    match (url, running) {
        (Some(url), _) => vec![
            format!("The Yard page for {branch} shows its Yard Log in full: {url}"),
            "Open it in your browser.".to_owned(),
        ],
        (None, Some(port)) => vec![format!(
            "A page server runs on port {port} but does not serve this tree yet, so the Yard \
             page has no address for it."
        )],
        (None, None) => {
            vec!["The page server stopped responding. Run `loft yard doctor`.".to_owned()]
        }
    }
}
