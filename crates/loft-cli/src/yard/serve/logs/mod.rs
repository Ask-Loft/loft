//! A branch's Yard Log as the page reads it, and the person's answers and decisions as the page
//! sends them. The tree's current branch's Yard Log reads as `loft yard read` gives it, with
//! every version of each block; one carried from another branch reads the same way, marked as
//! inherited, and takes no answer or decision. Answers are recorded through the same rules as
//! `loft yard answer`, on the channel `page`, and so are the person's comments (`comment`). Each
//! session's activity says whether the session has stopped, unheard for a minute, so that the
//! page ends what it left going on, and the events of a session that are not recorded are told of
//! beside it (`unposted`).

pub mod assembly;
pub mod comment;
mod intent;
pub mod markdown;
mod sub_assemblies;
pub mod token_sums;
mod unposted;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use yardlog::Channel;
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::session::SessionFile;
use yardlog_store::{Held, Place};

use super::events::Sessions;
use super::http::Response;
use crate::json;
use crate::yard::args::{Beyond, Runner};
use crate::yard::branch::{Branch, log_of};
use crate::yard::caller::{Caller, Continuations};
use crate::yard::commands::answer::{OUTCOME, PARTLY, Recorded, answer_input, record};
use crate::yard::commands::consultation;
use crate::yard::commands::read::following::Following;
use crate::yard::commands::read::{
    SCHEMA as READ_SCHEMA, named_nodes, settler, shown, with_models,
};
use crate::yard::failure::Failure;
use crate::yard::page::render_log::Selection;
use crate::yard::page::served::is_served;
use crate::yard::page::{render_spec_diff, sessions};
use crate::yard::session::guard::pinned;
use crate::yard::session::session_files;

const ANSWER_SCHEMA: &str = "loft-yard-answer/1";

/// The tree a request names, where the page server serves it.
fn served_tree(home: &Home, named: Option<&str>) -> Result<PathBuf, Response> {
    let Some(named) = named.filter(|named| !named.is_empty()) else {
        return Err(Response::refused(400, "tree", "the request names no tree"));
    };
    let tree = Path::new(named)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(named));
    match is_served(home, &tree) {
        Ok(true) => Ok(tree),
        Ok(false) => Err(Response::refused(
            404,
            "tree",
            &format!("the page server serves no tree {named}"),
        )),
        Err(failure) => Err(answer_failure(failure, READ_SCHEMA)),
    }
}

/// The answer to a request that failed.
fn answer_failure(failure: Failure, schema: &str) -> Response {
    match failure {
        Failure::Usage(message) => Response::refused(400, "usage", &message),
        Failure::Stopped(stop) => Response::json(409, &json::failure(schema, stop.errors)),
        Failure::Refused { fields, errors } => {
            Response::json(409, &json::result(schema, "refused", fields, errors))
        }
        Failure::Partial {
            outcome,
            fields,
            errors,
        } => Response::json(409, &json::result(schema, outcome, fields, errors)),
    }
}

/// `branch`'s Yard Log in the served tree `tree`, as the page reads it, with the steps of each
/// of an Assembly's tasks as `sessions` holds them.
pub fn read(
    home: &Home,
    sessions: &Sessions,
    (tree, branch): (Option<&str>, Option<&str>),
    port: u16,
) -> Response {
    let tree = match served_tree(home, tree) {
        Ok(tree) => tree,
        Err(refused) => return refused,
    };
    let place = match Place::locate(&YardGit::default(), &tree) {
        Ok(place) => place,
        Err(error) => return answer_failure(error.into(), READ_SCHEMA),
    };
    let branch = branch.or(place.branch.as_deref()).map(ToOwned::to_owned);
    let Some(branch) = branch else {
        return Response::refused(400, "branch", "the request names no branch");
    };
    let beyond = Beyond { port };
    let read = if place.branch.as_deref() == Some(branch.as_str()) {
        current(place, beyond)
    } else {
        inherited(&place, &branch, beyond)
    };
    match read {
        Ok(mut fields) => {
            let (heard, now) = (sessions::Heard::read(home), crate::yard::now().ok());
            // Never heard, or not heard for `sessions::STOPPED_AFTER`.
            let is_stopped =
                |session: &str| now.is_none_or(|now| sessions::stopped(heard.of(session), now));
            mark_stopped(&mut fields["activity"], is_stopped);
            fields["unposted"] = Value::Array(unposted::of(home, &fields, is_stopped));
            if fields["yardLog"]["assembly"].is_object() {
                fields["taskSteps"] = sessions.steps(home, &fields);
            }
            Response::json(200, &json::result(READ_SCHEMA, "read", fields, Vec::new()))
        }
        Err(failure) => answer_failure(failure, READ_SCHEMA),
    }
}

/// Marks each session's activity with whether the session `is_stopped`, by its key.
fn mark_stopped(activity: &mut Value, is_stopped: impl Fn(&str) -> bool) {
    let Some(entries) = activity.as_array_mut() else {
        return;
    };
    for entry in entries {
        let host = entry["host"].as_str().unwrap_or("claude-code");
        let session = entry["session"].as_str().unwrap_or_default();
        let key = yardlog::actor::identity::session_key(host, session);
        entry["stopped"] = json!(is_stopped(&key));
    }
}

/// The tree's current branch's Yard Log, as `loft yard read --versions` gives it: settled where
/// a merge left it unsettled, by the person, as a read with no agent settles it.
fn current(place: Place, beyond: Beyond) -> Result<Value, Failure> {
    let branch = Branch::at(YardGit::default(), place, beyond)?;
    let caller = Caller::new(&Runner::default());
    let held = branch.open(crate::yard::now()?, || settler(&caller, &branch))?;
    shown_with_versions(&branch, held, false)
}

/// Yard Log of a branch the tree is not on, carried from the branch it was cut from: rendered
/// as the current branch's is, never settled or written.
fn inherited(place: &Place, branch: &str, beyond: Beyond) -> Result<Value, Failure> {
    let branch = Branch::at(YardGit::default(), place.on(branch), beyond)?;
    let held = branch.store.read()?;
    if matches!(held, Held::Absent) {
        return Err(Failure::one("absent", "the branch has no Yard Log"));
    }
    shown_with_versions(&branch, held, true)
}

/// Yard Log as a read with every version renders it, recording nothing, with its Markdown
/// rendered, every submission it sent, the spec nodes an Assembly's tasks and decisions name with
/// those around them, where the tree's own Assembly's branch stands against its base, the merges
/// of sub-assemblies that moved that base and the commit of that branch that holds each state root
/// it pinned, a main's sub-assemblies, the activity its
/// sessions keep, the sums of their token totals, with a main's whole intent's, and of their
/// consultation files, and whether it is `inherited` from the branch the tree's was cut from.
fn shown_with_versions(branch: &Branch, held: Held, inherited: bool) -> Result<Value, Failure> {
    let selection = Selection {
        since: None,
        every_version: true,
        submissions: matches!(&held, Held::Log(_)),
    };
    let continuations = Continuations::read(Home::from_env().as_ref())?;
    let stages = consultation::titled(&held);
    let layout = match &held {
        Held::Log(log) => token_sums::placing::Layout::of(log),
        Held::Newer(_) | Held::Absent => token_sums::placing::Layout::default(),
    };
    // The nodes are read from what is held, which the read then takes.
    let nodes = named_nodes(&held)
        .and_then(|keys| render_spec_diff::around(log_of(&held)?, branch.tree(), &keys));
    // Only the tree's own branch stands against its base where the tree's HEAD is.
    let following = (!inherited).then(|| Following::of(branch, &held, true));
    let (subs, split) = sub_assemblies::of(branch, &held).unzip();
    let mut fields = shown(branch, held, &selection, &continuations)?.0;
    if let Some(nodes) = nodes {
        fields["yardLog"]["assembly"]["nodes"] = nodes;
    }
    if let Some(following) = following {
        following.put(&mut fields);
        pinned::put(branch, &mut fields);
    }
    if let Some(subs) = subs {
        fields["yardLog"]["assembly"]["subAssemblies"] = subs;
    }
    markdown::render_document(&mut fields);
    let activity = session_files::read(&branch.store, SessionFile::Activity);
    let totals = session_files::read(&branch.store, SessionFile::Tokens);
    with_models(&mut fields, &totals);
    fields["tokenSums"] = token_sums::sums(&totals, &activity);
    if let Some(split) = split {
        split.put(&mut fields["tokenSums"]);
    }
    layout.fill(&mut fields["tokenSums"]);
    fields["consultationSums"] = consultation::report(&branch.store, &activity, &stages).into();
    fields["activity"] = Value::Array(activity);
    fields["inherited"] = json!(inherited);
    Ok(fields)
}

/// What the page sent, as JSON, with the branch of the served tree it names: `{ tree, branch }`,
/// where the branch is the one the tree is on, since the page changes only that branch's Yard Log
/// and never one it inherited. A branch that cannot be located is answered by `fail`.
fn sent_to_branch(
    home: &Home,
    body: &[u8],
    port: u16,
    fail: impl FnOnce(Failure) -> Response,
) -> Result<(Value, Branch), Response> {
    let Ok(sent) = serde_json::from_slice::<Value>(body) else {
        return Err(Response::refused(
            400,
            "input",
            "the request's body is not JSON",
        ));
    };
    let tree = served_tree(home, sent["tree"].as_str())?;
    let branch = Branch::locate(&tree, Beyond { port }).map_err(fail)?;
    if sent["branch"].as_str() != Some(branch.store.branch()) {
        return Err(Response::refused(
            409,
            "inherited",
            "the page changes only the Yard Log of the branch the tree is on",
        ));
    }
    Ok((sent, branch))
}

/// Records the answers and decisions the page sent: `{ tree, branch, answers }`, each
/// answer as `loft yard answer` takes it, and keeps in `sessions` the end of each session's plan
/// mode that an approval makes.
pub fn answer(home: &Home, sessions: &Sessions, body: &[u8], port: u16) -> Response {
    let failed = |failure| answer_failure(failure, ANSWER_SCHEMA);
    let (sent, branch) = match sent_to_branch(home, body, port, failed) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let named = match answer_input::read(&sent["answers"]) {
        Ok(named) => named,
        Err(failure) => return answer_failure(failure, ANSWER_SCHEMA),
    };
    match record(&branch, &named, Channel::Page) {
        Ok(Recorded {
            fields,
            errors,
            plan_ends,
        }) => {
            if !plan_ends.is_empty() {
                sessions.record_events(home, &plan_ends);
            }
            let outcome = if errors.is_empty() { OUTCOME } else { PARTLY };
            Response::json(200, &json::result(ANSWER_SCHEMA, outcome, fields, errors))
        }
        Err(failure) => answer_failure(failure, ANSWER_SCHEMA),
    }
}
