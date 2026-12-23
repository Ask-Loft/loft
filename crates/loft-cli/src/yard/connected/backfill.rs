//! `loft yard backfill` (the `loft yard backfill` Feature): puts into the outbox what the Yard Logs
//! under the tree's `.yard/` hold, whenever and wherever it was written, for the Yard Server that
//! connected mode sends to in the tree; `loft yard flush` sends it. It reads one Yard Log at a
//! time, each under its own lock, and changes no file of any. What does not read, or cannot go, is
//! left out and named, and the rest is put. The person runs it, so it takes no `--session`.

use std::path::Path;

use serde_json::{Value, json};
use yardlog_store::git::YardGit;
use yardlog_store::outbox::{LeftOut, Outbox, Source};
use yardlog_store::session::branches;
use yardlog_store::{Past, Place, YardStore, YardStoreError};

use super::mode::{self, Mode};
use crate::escaped::Escaped;
use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::yard::args::BackfillArgs;
use crate::yard::failure::Failure;

const SCHEMA: &str = "loft-yard-backfill/1";
const OUTCOME: &str = "put";

/// What a backfill came to.
struct Backfilled {
    endpoint: String,
    /// How many Yard Logs it read.
    yard_logs: usize,
    /// How many versions of them the outbox holds an entry of.
    put: usize,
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
    let as_json = args.output.json();
    let done = match backfill(root) {
        Ok(done) => done,
        Err(failure) => return failure.finish(SCHEMA, as_json),
    };
    if as_json {
        json::print(&json::result(SCHEMA, OUTCOME, fields(&done), Vec::new()));
    } else {
        for line in lines(&done) {
            outln!("{line}");
        }
    }
    Finished::success(OUTCOME)
}

fn backfill(root: &Path) -> Result<Backfilled, Failure> {
    let place = Place::locate(&YardGit::default(), root)?;
    let outbox = match mode::here() {
        Mode::On(outbox) => outbox,
        Mode::Off(reason) => {
            let why = reason.said().unwrap_or_else(|| {
                "`git config loft.yardServer true` turns it on for the Yard Server of the kept \
                 sign-in"
                    .to_owned()
            });
            return Err(Failure::one("off", format!("connected mode is off: {why}")));
        }
    };
    let mut done = Backfilled {
        endpoint: outbox.endpoint().to_owned(),
        yard_logs: 0,
        put: 0,
        left_out: Vec::new(),
    };
    for branch in branches(&place.tree)? {
        let past = YardStore::new(place.on(&branch)).and_then(|store| store.history());
        done.add(&branch, past, &outbox)?;
    }
    Ok(done)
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
                let filled = outbox.put_all(&history.versions).map_err(|error| {
                    let dir = outbox.dir().display();
                    Failure::one(
                        "outbox",
                        format!("the outbox {dir} cannot be written: {error}"),
                    )
                })?;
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
        "leftOut": left_out,
    })
}

/// What a person reads: what was put, and a line for each thing left out. What the tree or the
/// outbox gave is written escaped.
fn lines(done: &Backfilled) -> Vec<String> {
    if done.yard_logs == 0 && done.left_out.is_empty() {
        return vec!["No Yard Log under .yard/: nothing to put".to_owned()];
    }
    let mut lines = vec![format!(
        "Put {} of {} into the outbox for {}; `loft yard flush` sends them",
        counted(done.put, "entry", "entries"),
        counted(done.yard_logs, "Yard Log", "Yard Logs"),
        Escaped(&done.endpoint)
    )];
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
