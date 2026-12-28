//! Connected mode (the Connected mode Feature Group): where it is on for a tree, as `mode` finds,
//! each version an agent writes there is copied into the outbox, and `loft yard flush` sends the
//! versions to Yard Server from there: to the address the two variables name, or, with neither
//! set, to each that a kept sign-in covers. The writing commands, the hooks and the page server
//! never send; the session of an agent host runs the flush in the background.
//!
//! One flush sends at a time for each home of Yard, under the lock `~/.yard/flush.lock`, taken
//! without waiting: a flush that finds it held ends at once as `busy`. A write never takes it, and
//! the backfill holds it while it changes the outbox.
//! Holding it, a flush keeps away from an address Yard Server asked it to come back to later, as
//! `~/.yard/flush.json` records, and goes on with the next; it records each run it makes at one.

pub(super) mod addresses;
pub(in crate::yard) mod awaiting;
mod backoff;
mod limits;
pub(super) mod record;
mod sending;
mod settle;
#[cfg(test)]
mod tests;
mod whole;

use std::collections::BTreeSet;
use std::time::Duration;

use loft_ports::PortError;
use loft_ports::clock::{Clock, SystemClock};
use loft_ports::lock::{self, Locked};
use yardlog_store::home::{Home, HomeFile};
use yardlog_store::outbox::{self, Outbox};

use crate::finish::Finished;
use crate::machine::environment;
use crate::yard::args::FlushArgs;
use addresses::Address;
use limits::Limits;
use record::Record;
use sending::Flushed;
use settle::Failed;
use whole::Whole;

/// The variable that names how many seconds a flush waits for an answer: Yard Server's to a batch,
/// or an authorization server's to the refresh of a token.
pub const TIMEOUT: &str = "LOFT_YARD_SERVER_TIMEOUT";

/// The lock a flush holds while it sends, in the home of Yard.
pub const LOCK: &str = "flush.lock";

/// The most a flush waits for one such answer, unless [`TIMEOUT`] says.
const WAIT: Duration = Duration::from_secs(10);

/// The most seconds [`TIMEOUT`] may name: a run that waits no longer for its last batch ends
/// before whoever started it stops it, 6 minutes after it began.
const MOST_WAIT: u64 = 60;

/// Whether a flush has work it may do at `now`, in seconds since the Unix epoch: the outbox holds
/// an entry for one of the addresses there is a token for, one that no recorded time keeps a run
/// away from yet, and `~/.yard/flush.json` does not mark its version `later` until a time that has
/// not come. It reads the kept sign-ins only where the outbox holds a file that may be an entry;
/// it reads the entries only until it finds one, and passes over those put off by their names
/// alone. It runs no git.
pub(in crate::yard) fn due(home: &Home, now: u64) -> bool {
    due_for(home, addresses::given, now)
}

/// [`due`] for the addresses that `given` gives, asked only where the outbox holds a file that may
/// be an entry.
fn due_for(home: &Home, given: impl FnOnce() -> Vec<Address>, now: u64) -> bool {
    let dir = home.outbox_dir();
    if outbox::is_empty(&dir).unwrap_or(true) {
        return false;
    }
    let addresses = given();
    let mut records = record::read_all(home);
    let mut endpoints = BTreeSet::new();
    let mut deferred = BTreeSet::new();
    for Address { endpoint, .. } in addresses {
        let last = records.remove(&endpoint).unwrap_or_default();
        if last.paused(now).is_none() {
            endpoints.insert(endpoint);
            deferred.extend(last.deferred(now));
        }
    }
    !endpoints.is_empty() && outbox::holds_one(&dir, &endpoints, &deferred).unwrap_or(false)
}

/// How long a flush waits for an answer: `seconds` where [`TIMEOUT`] gives them, else 10 seconds.
fn wait_of(seconds: Option<u64>) -> Duration {
    seconds.map_or(WAIT, Duration::from_secs)
}

/// How long this flush waits for an answer, or why [`TIMEOUT`] does not say.
fn wait() -> Result<Duration, String> {
    let Some(value) = environment::text(TIMEOUT) else {
        return Ok(WAIT);
    };
    match value.parse::<u64>() {
        Ok(seconds) if (1..=MOST_WAIT).contains(&seconds) => Ok(wait_of(Some(seconds))),
        _ => Err(format!(
            "{TIMEOUT}={}: not a whole number of seconds from 1 to {MOST_WAIT}",
            crate::escaped::Escaped(&value)
        )),
    }
}

/// `loft yard flush`: sends the outbox's entries for each address there is a token for to its Yard
/// Server, batch after batch, under the lock of the flush. It asks no repository, takes no session
/// and writes nothing of Yard Log.
pub fn run(args: &FlushArgs) -> Finished {
    whole(addresses::given()).report(args.output.json())
}

fn whole(addresses: Vec<Address>) -> Whole {
    if addresses.is_empty() {
        return Whole::off();
    }
    let Some(home) = Home::from_env() else {
        let why = "there is a Yard Server to send to, but no home directory is known to keep the \
                   outbox in";
        return Whole::of(Vec::new()).failing(Failed::outbox(why.to_owned()));
    };
    match lock::try_lock(&home.dir().join(LOCK)) {
        Ok(Some(_held)) => {
            // The system's clock, which `SOURCE_DATE_EPOCH` does not pin, as
            // `crate::connect::remote::now` reads it, so that a pause Yard Server asks for ends in
            // real time.
            sweep(&home, addresses, &SystemClock::default(), wait())
        }
        Ok(None) => unlocked(&home, addresses),
        Err(error) => unlocked(&home, addresses).failing(Failed::outbox(format!(
            "the lock of the flush cannot be taken: {error}"
        ))),
    }
}

/// The lock of the flush, for `loft yard backfill`, held until it is dropped: a flush that finds it
/// held is `busy`. Where another holds it, `waits` is called once, and the lock is waited for.
pub(super) fn held(home: &Home, waits: impl FnOnce()) -> Result<Locked, PortError> {
    let path = home.dir().join(LOCK);
    if let Some(held) = lock::try_lock(&path)? {
        return Ok(held);
    }
    waits();
    lock::lock(&path)
}

/// The result of a run that did not get the lock, with the pause and the versions marked `later`
/// of each address as `~/.yard/flush.json` records them.
fn unlocked(home: &Home, addresses: Vec<Address>) -> Whole {
    let mut records = record::read_all(home);
    let now = crate::connect::remote::now().unwrap_or_default();
    let each = addresses.into_iter().map(|Address { endpoint, .. }| {
        let last = records.remove(&endpoint).unwrap_or_default();
        let flushed = aside("busy", &home.outbox(&endpoint), last, now);
        (endpoint, flushed)
    });
    Whole::of(each.collect())
}

/// The run that holds the lock: it sends to one address after another, first to one with no run
/// recorded, then to the one whose last run ended the longest ago, whatever became of the one
/// before. It waits for each answer as `wait` says, or makes no request where that says why not.
fn sweep(
    home: &Home,
    mut addresses: Vec<Address>,
    clock: &dyn Clock,
    wait: Result<Duration, String>,
) -> Whole {
    let mut records = record::read_all(home);
    addresses.sort_by_key(|address| records.get(&address.endpoint).map(|last| last.ended));
    let limits = wait.map(|wait| Limits::new(clock, wait));
    let each = addresses.into_iter().map(|address| {
        let last = records.remove(&address.endpoint).unwrap_or_default();
        let flushed = send(home, &address, last, clock, &limits);
        (address.endpoint, flushed)
    });
    Whole::of(each.collect())
}

/// The sending of a run to `address`, after `last`, the record of its last run: none where a time
/// before which no run makes a request has not come, or the time of the run has passed, else
/// recorded in `~/.yard/flush.json` with the pause it leaves.
fn send(
    home: &Home,
    address: &Address,
    last: Record,
    clock: &dyn Clock,
    limits: &Result<Limits<'_>, String>,
) -> Flushed {
    let outbox = home.outbox(&address.endpoint);
    let now = clock.now().unwrap_or_default();
    if last.paused(now).is_some() {
        return aside("paused", &outbox, last, now);
    }
    let limits = match settle::refused(&outbox) {
        Some(why) => Err(why),
        None => limits.as_ref().map_err(Clone::clone),
    };
    match limits {
        // Not recorded, so that the next run sends first to the address this one had no time for.
        Ok(limits) if !limits.has_time() => aside("empty", &outbox, last, now),
        Ok(limits) => {
            let flushed = sending::drain(&outbox, &address.credential, limits, &last);
            let flushed = left(flushed, &outbox);
            let ended = clock.now().unwrap_or(now);
            let pause = backoff::after(last.failures, &flushed, ended, backoff::draw());
            recorded(home, outbox.endpoint(), last, flushed, ended, pause)
        }
        // A run that makes no request, for an address the network client refuses or a wait it
        // cannot take, adds no pause.
        Err(why) => {
            let failed = left(Flushed::failed(Failed::yard_server(why)), &outbox);
            let pause = (last.failures, None);
            recorded(home, outbox.endpoint(), last, failed, now, pause)
        }
    }
}

/// `flushed`, the run for `endpoint` that ended at `ended`, once `~/.yard/flush.json` records it
/// in place of `last`, with `pause`: the failed runs in a row, and the time before which no run
/// makes a request.
fn recorded(
    home: &Home,
    endpoint: &str,
    last: Record,
    mut flushed: Flushed,
    ended: u64,
    pause: (u32, Option<u64>),
) -> Flushed {
    let (failures, not_before) = pause;
    let run = record::Run {
        ended,
        outcome: flushed.outcome,
        why: flushed.failed.first().map(|failed| failed.why.clone()),
        refused_clients: flushed
            .failed
            .iter()
            .flat_map(|failed| failed.refused_clients.clone())
            .collect(),
        not_before,
        later: &flushed.put_off,
        later_at: flushed.later_at,
        failures,
    };
    match record::replace(home, endpoint, &run, &flushed.waiting) {
        Ok(written) => {
            flushed.not_before = written.paused(ended);
            flushed.held = written.later_keys();
        }
        Err(error) => {
            // The pause still holds for whoever started the run, though no later run sees it.
            flushed.not_before = not_before.filter(|time| *time > ended);
            flushed.held = last.later_keys();
            flushed.fail(Failed::outbox(format!(
                "{} cannot be written: {error}",
                home.path(HomeFile::Flush).display()
            )));
        }
    }
    flushed
}

/// `flushed` with what is left in `outbox` after it: the keys of the entries for its address,
/// and the entries of a newer format, passed over.
fn left(flushed: Flushed, outbox: &Outbox) -> Flushed {
    let mut survey = outbox::survey(outbox.dir()).unwrap_or_default();
    let waiting = survey.waiting.remove(outbox.endpoint()).unwrap_or_default();
    Flushed {
        waiting: waiting.into_iter().collect(),
        skipped: survey.newer,
        ..flushed
    }
}

/// The result of a run that sent nothing and came to `outcome`, with what is left in `outbox`, and
/// the pause at `now` and the keys marked `later` that `last`, the record of the address's last
/// run, holds.
fn aside(outcome: &'static str, outbox: &Outbox, last: Record, now: u64) -> Flushed {
    let quiet = Flushed {
        not_before: last.paused(now),
        held: last.later_keys(),
        ..Flushed::quiet(outcome)
    };
    left(quiet, outbox)
}
