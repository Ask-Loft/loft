//! `loft yard backfill` (the `loft yard backfill` Feature): puts into the outbox what the Yard Logs
//! under the tree's `.yard/` hold, whenever and wherever it was written, for the Yard Server that
//! connected mode sends to in the tree; `loft yard flush` sends it. Before that it takes back into
//! the outbox what that Yard Server refused, of any tree. All the while it holds the lock of the
//! flush, so that no flush removes an entry it has just replaced. It reads one Yard Log at a time,
//! each under its own lock, and changes no file of any. It follows no symbolic link, since a
//! repository can carry one that leads to the Yard Log of another. What does not read, or cannot
//! go, is left out and named, and the rest is put. The person runs it, so it takes no `--session`.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::outbox::{LeftOut, Outbox, Source};
use yardlog_store::session::{Found, found};
use yardlog_store::{Past, Place, YARD, YardStore, YardStoreError};

use super::flush;
use super::mode::{self, Mode};
use crate::escaped::Escaped;
use crate::finish::Finished;
use crate::out::errln;
use crate::yard::args::BackfillArgs;
use crate::yard::failure::{self, Failure};

const SCHEMA: &str = "loft-yard-backfill/1";
const OUTCOME: &str = "put";

/// What a backfill came to.
struct Backfilled {
    endpoint: String,
    /// How many Yard Logs it read.
    yard_logs: usize,
    /// How many versions of them the outbox holds an entry of.
    put: usize,
    /// How many entries it took out of `dead/`.
    taken_back: usize,
    left_out: Vec<Left>,
}

/// Something left out.
struct Left {
    branch: String,
    /// What of the branch's Yard Log it is; none where it is the whole of it.
    of: Option<Source>,
    reason: String,
}

pub fn run(root: &Path, args: &BackfillArgs) -> Finished {
    let mut said = String::new();
    let done = backfill(root).map(|done| {
        said = lines(&done).join("\n");
        (OUTCOME, fields(&done))
    });
    failure::end(SCHEMA, args.output.json(), done, |_, _| said)
}

fn backfill(root: &Path) -> Result<Backfilled, Failure> {
    let place = Place::locate(&YardGit::default(), root)?;
    let outbox = match mode::of(Some(&place.tree)) {
        Mode::On(outbox) => outbox,
        Mode::Off(reason) => {
            let why = reason.said().unwrap_or_else(|| {
                format!(
                    "`git config {} true` turns it on for the Yard Server of the kept sign-in",
                    mode::SETTING
                )
            });
            return Err(Failure::one("off", format!("connected mode is off: {why}")));
        }
    };
    if fs::symlink_metadata(place.tree.join(YARD)).is_ok_and(|yard| yard.is_symlink()) {
        let why = format!("`{YARD}` is a symbolic link, which is not followed");
        return Err(Failure::one("link", why));
    }
    // Connected mode is on only where there is a home of Yard, and so a lock.
    let _held = Home::from_env()
        .map(|home| flush::held(&home, say_it_waits))
        .transpose()
        .map_err(|error| {
            // The error names the lock by its path.
            let why = format!("the lock of the flush cannot be taken: {error}");
            Failure::one("outbox", why)
        })?;
    // First, so that a version a Yard Log of the tree holds then goes as that Yard Log gives it.
    let taken_back = outbox
        .take_back()
        .map_err(|error| unwritten(&outbox, &error))?;
    let mut done = Backfilled {
        endpoint: outbox.endpoint().to_owned(),
        yard_logs: 0,
        put: 0,
        taken_back,
        left_out: Vec::new(),
    };
    let Found { branches, links } = found(&place.tree)?;
    for branch in branches {
        let past = YardStore::new(place.on(&branch)).and_then(|store| store.history());
        done.add(&branch, past, &outbox)?;
    }
    done.left_out.extend(links.into_iter().map(|branch| Left {
        branch,
        of: None,
        reason: "it is a symbolic link, which is not followed".to_owned(),
    }));
    // Stable, so that what is left out of one Yard Log keeps its order.
    done.left_out
        .sort_by(|one, other| one.branch.cmp(&other.branch));
    Ok(done)
}

fn say_it_waits() {
    errln!("waiting until the flush, or another backfill, that runs now has ended");
}

/// The failure of an outbox that `error` kept from being written.
fn unwritten(outbox: &Outbox, error: &YardStoreError) -> Failure {
    let dir = outbox.dir().display();
    Failure::one(
        "outbox",
        format!("the outbox {dir} cannot be written: {error}"),
    )
}

impl Backfilled {
    /// Puts into `outbox` what `past`, the Yard Log of `branch` as it was read, holds. One that is
    /// gone since the branches were listed holds nothing.
    fn add(
        &mut self,
        branch: &str,
        past: Result<Past, YardStoreError>,
        outbox: &Outbox,
    ) -> Result<(), Failure> {
        let unread = match past {
            Ok(Past::Absent) => return Ok(()),
            Ok(Past::Held(history)) => {
                let filled = outbox
                    .put_all(&history.versions)
                    .map_err(|error| unwritten(outbox, &error))?;
                self.yard_logs += 1;
                self.put += filled.put;
                let left_out = history.left_out.into_iter().chain(filled.left_out);
                self.left_out
                    .extend(left_out.map(|LeftOut { of, reason }| Left {
                        branch: branch.to_owned(),
                        of: Some(of),
                        reason,
                    }));
                return Ok(());
            }
            Ok(Past::Newer(format)) => format!("written in {format}, newer than this `loft` reads"),
            Ok(Past::Linked(link)) => {
                format!("it holds a symbolic link, `{link}`, and none is followed")
            }
            Err(error) => error.to_string(),
        };
        self.left_out.push(Left {
            branch: branch.to_owned(),
            of: None,
            reason: unread,
        });
        Ok(())
    }
}

fn fields(done: &Backfilled) -> Value {
    let left_out: Vec<Value> = (done.left_out.iter())
        .map(|left| {
            let mut entry = json!({ "branch": left.branch, "reason": left.reason });
            match &left.of {
                Some(Source::Block(id)) => entry["block"] = json!(id),
                Some(Source::File(name)) => entry["file"] = json!(name),
                None => {}
            }
            entry
        })
        .collect();
    json!({
        "endpoint": done.endpoint,
        "yardLogs": done.yard_logs,
        "put": done.put,
        "takenBack": done.taken_back,
        "leftOut": left_out,
    })
}

/// What a person reads: what was put, what was taken back, where anything was, and a line for each
/// thing left out. What the tree or the outbox gave is written escaped.
fn lines(done: &Backfilled) -> Vec<String> {
    let put = if done.yard_logs == 0 && done.left_out.is_empty() {
        "No Yard Log under .yard/: nothing to put".to_owned()
    } else {
        format!(
            "Put {} of {} into the outbox for {}; `loft yard flush` sends them",
            counted(done.put, "entry", "entries"),
            counted(done.yard_logs, "Yard Log", "Yard Logs"),
            Escaped(&done.endpoint)
        )
    };
    let mut lines = vec![put];
    if done.taken_back > 0 {
        lines.push(format!(
            "Took back {} that Yard Server refused; `loft yard flush` sends {} again",
            counted(done.taken_back, "entry", "entries"),
            if done.taken_back == 1 { "it" } else { "them" }
        ));
    }
    lines.extend(done.left_out.iter().map(|left| {
        let whose = match &left.of {
            None => left.branch.clone(),
            Some(Source::Block(name) | Source::File(name)) => format!("{}, {name}", left.branch),
        };
        let reason = Escaped(&left.reason);
        format!("Left out of {}: {reason}", Escaped(&whose))
    }));
    lines
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
