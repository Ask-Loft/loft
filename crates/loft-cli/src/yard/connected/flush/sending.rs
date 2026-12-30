//! The sending (the Send versions to Yard Server Feature): one run takes the oldest entries of
//! the outbox for its address, at most 16 and at most 1 MiB of them, sends them as one batch of
//! versions through the network client, settles each entry by Yard Server's answer, and takes the
//! next batch, until no entry is left that it may send, or 5 minutes have passed. Entries put into
//! the outbox while a batch is on its way go in a later batch of the same run. A batch too large
//! for something on the way goes as two batches, its halves. Where Yard Server asks it to come
//! back later, the run ends `paused`. Where it refuses the token of a kept sign-in, the same
//! request goes again with that of the next; where no other gives one, the run ends `failed` at
//! once, whichever request it answered so.
//!
//! After a batch that does not go (the Get past a version that does not go Feature), the run sends
//! a probe, one other entry alone. Where the probe does not go either, or there is none, the run
//! ends `failed` with every entry where it was. Where the probe goes, the rest of the batch goes in
//! halves, and halves of halves, until each part goes or holds one entry; one that does not go
//! alone is sent once more right away, and marked `later` where it does not go then either, and the
//! run goes on without it.

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use yardlog::codec::connected::batch::{MOST_BYTES, MOST_RECORDS};
use yardlog_store::outbox::{Entry, Outbox};

use super::addresses::{Credential, Tokens};
use super::limits::Limits;
use super::record::Record;
use super::settle::{Failed, Sender, Sent, Settled, Stayed};

/// What one run did at one address.
#[derive(Debug)]
pub(super) struct Flushed {
    pub outcome: &'static str,
    /// The versions Yard Server stored or already held, in every batch of the run.
    pub sent: usize,
    /// The entries of a newer format passed over.
    pub skipped: usize,
    /// The files moved into `dead/` in the run.
    pub dead: usize,
    /// Why the run failed: neither a batch nor its probe went, an entry could not be settled, no
    /// sign-in gave a token, Yard Server refused it, the outbox does not read, the address or the
    /// wait is refused, or `~/.yard/flush.json` cannot be written.
    pub failed: Vec<Failed>,
    /// The versions the run marked `later`, by key, each with its code: those Yard Server will take
    /// later, and those that did not go alone.
    pub put_off: BTreeMap<String, String>,
    /// The keys of the entries for the address left in the outbox, put off ones included.
    pub waiting: BTreeSet<String>,
    /// The keys `~/.yard/flush.json` marks `later`.
    pub held: BTreeSet<String>,
    /// The time a `Retry-After` of the run asked it not to come back before, in seconds.
    pub retry_after: Option<u64>,
    /// When the run last marked a version `later`, in seconds.
    pub later_at: Option<u64>,
    /// Whether a batch of the run went.
    pub went: bool,
    /// The time before which no run makes a request, in seconds, as recorded once the run ended,
    /// where it has not passed.
    pub not_before: Option<u64>,
}

impl Flushed {
    /// The result `outcome` of a run that has sent and moved nothing.
    pub fn quiet(outcome: &'static str) -> Self {
        Self {
            outcome,
            sent: 0,
            skipped: 0,
            dead: 0,
            failed: Vec::new(),
            put_off: BTreeMap::new(),
            waiting: BTreeSet::new(),
            held: BTreeSet::new(),
            retry_after: None,
            later_at: None,
            went: false,
            not_before: None,
        }
    }

    pub fn failed(failed: Failed) -> Self {
        Self {
            failed: vec![failed],
            ..Self::quiet("failed")
        }
    }

    pub fn fail(&mut self, failed: Failed) {
        self.outcome = "failed";
        self.failed.push(failed);
    }

    /// The entries for the address left in the outbox whose versions are marked `later`, in this
    /// run or in `~/.yard/flush.json`.
    pub fn later(&self) -> usize {
        self.waiting.iter().filter(|key| self.is_later(key)).count()
    }

    /// The entries for the address left in the outbox, other than those put off and skipped.
    pub fn remaining(&self) -> usize {
        self.waiting
            .iter()
            .filter(|key| !self.is_later(key))
            .count()
    }

    fn is_later(&self, key: &str) -> bool {
        self.put_off.contains_key(key) || self.held.contains(key)
    }
}

/// Entries to send as one batch.
struct Part {
    entries: Vec<Entry>,
    step: Step,
}

/// Where the sending of a part stands.
#[derive(Clone, Copy)]
enum Step {
    /// A batch as it was taken from the outbox, or a half of one that was too large.
    Taken,
    /// What is left of a batch that did not go and whose probe went, or a part of it: it gets no
    /// probe of its own.
    Probed,
    /// The one entry of such a part, which did not go: it is sent once more.
    OnceMore,
}

/// The sending of one run to one address.
struct Run<'a> {
    sender: Sender<'a>,
    tokens: Tokens<'a>,
    /// The runs in a row before this one that made a request and failed.
    failures: u32,
    /// The keys of the entries the run sends no more: those put off before it, and those it has
    /// settled or marked.
    done: BTreeSet<String>,
    /// What is left to send of the batches taken from the outbox, the next part last.
    parts: Vec<Part>,
    flushed: Flushed,
}

/// Runs the sending of `outbox` within `limits`, with the token `credential` gives, asked for once
/// there is an entry to send, after `last`, the record of the address's last run: it passes over
/// the entries put off less than an hour before. What it leaves in the outbox is for its caller to
/// add.
pub(super) fn drain(
    outbox: &Outbox,
    credential: &Credential,
    limits: &Limits<'_>,
    last: &Record,
) -> Flushed {
    let done = last.deferred(limits.now());
    let mut flushed = Flushed::quiet("empty");
    let Some(first) = take(outbox, &done, &mut flushed) else {
        return flushed;
    };
    let mut tokens = Tokens::new(credential, limits);
    let token = match tokens.give() {
        Ok(token) => token,
        Err(failed) => {
            flushed.fail(failed);
            return flushed;
        }
    };
    let mut run = Run {
        sender: Sender {
            outbox,
            token,
            limits,
        },
        tokens,
        failures: last.failures,
        done,
        parts: vec![first],
        flushed,
    };
    while !run.ended() && limits.has_time() {
        let Some(part) = run.next() else { break };
        run.send(part);
    }
    run.flushed
}

/// A new batch from `outbox`, passing over the entries whose keys `done` holds, where it holds
/// another; `flushed` counts the files it moved aside, and why it could not be read.
fn take(outbox: &Outbox, done: &BTreeSet<String>, flushed: &mut Flushed) -> Option<Part> {
    match outbox.take_after(MOST_RECORDS, MOST_BYTES, done) {
        Ok(taken) => {
            flushed.dead += taken.dead;
            (!taken.entries.is_empty()).then_some(Part {
                entries: taken.entries,
                step: Step::Taken,
            })
        }
        Err(error) => {
            flushed.fail(Failed::outbox(error.to_string()));
            None
        }
    }
}

impl Run<'_> {
    /// Whether the run has failed or been asked to come back later.
    fn ended(&self) -> bool {
        !self.flushed.failed.is_empty() || self.flushed.retry_after.is_some()
    }

    /// The next part of a batch taken before, or else a new batch from the outbox, where it holds
    /// an entry the run may send.
    fn next(&mut self) -> Option<Part> {
        let waiting = self.parts.pop();
        waiting.or_else(|| take(self.sender.outbox, &self.done, &mut self.flushed))
    }

    fn send(&mut self, mut part: Part) {
        self.flushed.outcome = "sent";
        match self.sender.send(&part.entries) {
            Sent::Went(settled) => self.went(&part.entries, settled),
            Sent::ComeBack(time) => self.pause(time),
            Sent::TooLarge => self.halve(part),
            Sent::TokenRefused(refused) => {
                if self.takes_another_token(refused) {
                    self.parts.push(part);
                }
            }
            Sent::Stayed(stayed) => match (part.step, part.entries.as_slice()) {
                (Step::Taken, _) => self.probe(part, stayed),
                (Step::OnceMore, [entry]) => self.mark(entry, stayed.mark),
                (Step::Probed, [_]) => {
                    part.step = Step::OnceMore;
                    self.parts.push(part);
                }
                (Step::Probed | Step::OnceMore, _) => self.halve(part),
            },
        }
    }

    /// Whether another sign-in gives the token that the run now sends with, once Yard Server has
    /// refused the last, as `refused` says; the run fails where none does.
    fn takes_another_token(&mut self, refused: Failed) -> bool {
        match self.tokens.after(refused) {
            Ok(token) => {
                self.sender.token = token;
                true
            }
            Err(failed) => {
                self.flushed.fail(failed);
                false
            }
        }
    }

    /// Finds out by a probe whether Yard Server takes anything now, once the batch `part` did not
    /// go, as `stayed` says: where it does, the rest of the batch is left to send in halves; where
    /// it refuses the token and no other sign-in gives one, that is what the run failed for.
    fn probe(&mut self, mut part: Part, stayed: Stayed) {
        let Some(probe) = self.other_than(&part) else {
            return self.flushed.fail(Failed::yard_server(stayed.why));
        };
        let sent = loop {
            if !self.sender.limits.has_time() {
                return self.flushed.fail(Failed::yard_server(stayed.why));
            }
            let sent = self.sender.send(slice::from_ref(&probe));
            let Sent::TokenRefused(refused) = sent else {
                break sent;
            };
            if !self.takes_another_token(refused) {
                return;
            }
        };
        match sent {
            Sent::Went(settled) => self.went(slice::from_ref(&probe), settled),
            Sent::ComeBack(time) => return self.pause(time),
            _ => return self.flushed.fail(Failed::yard_server(stayed.why)),
        }
        if self.ended() {
            return;
        }
        part.entries.retain(|entry| entry.key != probe.key);
        part.step = Step::Probed;
        self.halve(part);
    }

    /// The entry to probe with after the batch `part` did not go: of those the run may still send,
    /// the newest once a batch has gone, and one place before it for each run in a row that has
    /// failed since. The one entry of a batch is no probe of its own. An outbox that cannot be
    /// listed gives none.
    fn other_than(&self, part: &Part) -> Option<Entry> {
        let mut passed = self.done.clone();
        if let [entry] = part.entries.as_slice() {
            passed.insert(entry.key.clone());
        }
        let failures = if self.flushed.went { 0 } else { self.failures };
        let places = usize::try_from(failures).unwrap_or(usize::MAX);
        let outbox = self.sender.outbox;
        outbox.before_newest(places, &passed).ok().flatten()
    }

    /// Puts the halves of `part` before what is left to send, the older first; one entry stays
    /// whole.
    fn halve(&mut self, part: Part) {
        let Part {
            entries: mut older,
            step,
        } = part;
        let newer = older.split_off((older.len() / 2).max(1));
        for entries in [newer, older] {
            if !entries.is_empty() {
                self.parts.push(Part { entries, step });
            }
        }
    }

    /// Adds what became of `entries`, a batch that went, some of which a part left to send may
    /// still hold.
    fn went(&mut self, entries: &[Entry], settled: Settled) {
        for entry in entries {
            self.done.insert(entry.key.clone());
            for part in &mut self.parts {
                part.entries.retain(|left| left.key != entry.key);
            }
        }
        self.parts.retain(|part| !part.entries.is_empty());
        self.flushed.went = true;
        self.flushed.sent += settled.sent;
        self.flushed.dead += settled.dead;
        for (key, code) in settled.later {
            self.put_off(key, code);
        }
        for failed in settled.failed {
            self.flushed.fail(failed);
        }
    }

    /// Marks the version of `entry`, which did not go alone twice, `later` with `mark`.
    fn mark(&mut self, entry: &Entry, mark: String) {
        self.done.insert(entry.key.clone());
        self.put_off(entry.key.clone(), mark);
    }

    fn put_off(&mut self, key: String, code: String) {
        self.flushed.put_off.insert(key, code);
        self.flushed.later_at = Some(self.sender.limits.now());
    }

    fn pause(&mut self, time: u64) {
        self.flushed.outcome = "paused";
        self.flushed.retry_after = Some(time);
    }
}
