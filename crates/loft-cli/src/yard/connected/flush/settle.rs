//! One request of the sending: a batch sent as `POST <endpoint>/batches`, and what it came to.
//! Where the batch went, each of its entries is settled by Yard Server's answer: a version it
//! stored or already held leaves the outbox; one it holds other contents for, or refused, is moved
//! into `dead/` with the reason, as is every entry of a batch it refused whole with `400` or `413`
//! and its own code; one it will take later stays. A version the answer gives no outcome this
//! `loft` knows is settled by nothing, and fails the run.
//!
//! Any other answer settles nothing. A `413` to a batch of several versions says it is too large,
//! whoever answered it. A `429` or `503` whose `Retry-After` reads as a time that can be dated asks
//! the run to come back later. A `401` with Yard Server's own code says that it refuses the token,
//! and nothing of a version: no batch would go with it. After every other answer, a `400`,
//! `401` or `413` without Yard Server's own code among them, which comes from something on the way,
//! such as a proxy, the batch did not go, nor did it where no answer came.

use std::collections::BTreeMap;
use std::slice;

use serde_json::Value;
use yardlog::Time;
use yardlog::codec::connected::answer::{self as batch_answer, Outcome};
use yardlog::codec::connected::batch::batch;
use yardlog_store::outbox::{Entry, Outbox};

use super::limits::Limits;
use crate::connect::remote::KEPT_LOGIN;
use crate::connect::remote::signins::Companion;
use crate::escaped::Escaped;
use crate::machine::network;

/// The path that takes a batch of versions, under Yard Server's address.
const BATCHES: &str = "batches";

/// The longest a `Retry-After` keeps the sending away, in seconds.
const MOST_PAUSE: u64 = 60 * 60;

/// The code of Yard Server's own refusal with `status`: of the token with `401`, or of a batch for
/// good with `413` or `400`.
fn own_code(status: u16) -> &'static str {
    match status {
        401 => "unauthenticated",
        413 => "payload_too_large",
        _ => "invalid_request",
    }
}

/// What a failure is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Yard Server, or the way to it.
    YardServer,
    /// The kept sign-ins: none gave a token, or Yard Server refused the token that one gave.
    SignIn,
    /// The outbox on the machine.
    Outbox,
}

impl Kind {
    /// The kind as an error of the result names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::YardServer => "yard-server",
            Self::SignIn => "sign-in",
            Self::Outbox => "outbox",
        }
    }

    /// Whether a run that failed so counts among the runs in a row after which the flush keeps
    /// away from its address: one whose batch did not go, one that got no token to send with, and
    /// one whose token was refused.
    pub fn keeps_away(self) -> bool {
        match self {
            Self::YardServer | Self::SignIn => true,
            Self::Outbox => false,
        }
    }
}

/// Why a run ends `failed`: what the failure is about, what its error says, and the client of each
/// kept sign-in that was refused, where the address waits for a new one.
#[derive(Debug)]
pub(super) struct Failed {
    pub kind: Kind,
    pub why: String,
    pub refused_clients: Vec<String>,
}

impl Failed {
    pub fn yard_server(why: String) -> Self {
        Self {
            kind: Kind::YardServer,
            why,
            refused_clients: Vec::new(),
        }
    }

    pub fn sign_in(why: String, refused_clients: Vec<String>) -> Self {
        Self {
            kind: Kind::SignIn,
            why,
            refused_clients,
        }
    }

    pub fn outbox(why: String) -> Self {
        Self {
            kind: Kind::Outbox,
            why,
            refused_clients: Vec::new(),
        }
    }
}

/// What one request came to.
pub(super) enum Sent {
    /// The batch went: Yard Server answered it with a `200` that reads, or refused it for good
    /// with its own code, and its entries are settled.
    Went(Settled),
    /// Yard Server refused the batch for now, and asked the run not to come back before this
    /// time, in seconds since the Unix epoch.
    ComeBack(u64),
    /// The batch, of more than one version, was answered `413`.
    TooLarge,
    /// Yard Server refused the token, which ends the run with this failure where no other sign-in
    /// gives one.
    TokenRefused(Failed),
    /// The batch did not go.
    Stayed(Stayed),
}

/// Why a batch did not go.
pub(super) struct Stayed {
    /// What the error of a run it ends says.
    pub why: String,
    /// What its version is marked with, where it held one alone: the status of the answer with the
    /// code it gave, or `no-answer`.
    pub mark: String,
}

impl Stayed {
    /// A batch answered `status` with `body`, which did not go for the reason `why`.
    fn answered(status: u16, body: &[u8], why: String) -> Sent {
        let mark = match code(body) {
            Some(code) => format!("{status} {code}"),
            None => status.to_string(),
        };
        Sent::Stayed(Self { why, mark })
    }
}

/// What became of the entries of a batch that went.
#[derive(Debug, Default)]
pub(super) struct Settled {
    /// The versions Yard Server stored or already held.
    pub sent: usize,
    /// The entries moved into `dead/`.
    pub dead: usize,
    /// The keys of the entries whose versions Yard Server will take later, each with its code.
    pub later: Vec<(String, String)>,
    /// Why an entry could not be settled.
    pub failed: Vec<Failed>,
}

/// Why the network client refuses `outbox`'s address, where it does: then no batch is sent.
pub(super) fn refused(outbox: &Outbox) -> Option<String> {
    let url = format!("{}/{BATCHES}", outbox.endpoint());
    network::allowed(&url).is_none().then(|| {
        format!(
            "the address {} is refused: {}",
            Escaped(outbox.endpoint()),
            network::CONTACTED
        )
    })
}

/// A token to send with, and the kept sign-in that gave it, where one did.
pub(super) struct Token<'a> {
    pub bearer: String,
    pub sign_in: Option<&'a Companion>,
}

/// What sends the batches of one run to the address of `outbox`, which the network client
/// accepts, with `token`.
pub(super) struct Sender<'a> {
    pub outbox: &'a Outbox,
    pub token: Token<'a>,
    pub limits: &'a Limits<'a>,
}

impl Sender<'_> {
    /// Sends `entries` as one batch and settles each entry where it went; a `Retry-After` counts
    /// from the time the clock gives once it answered.
    pub fn send(&self, entries: &[Entry]) -> Sent {
        let records: Vec<&str> = entries.iter().map(|entry| entry.record.as_str()).collect();
        let body = batch(&records);
        let url = format!("{}/{BATCHES}", self.outbox.endpoint());
        let bearer = format!("Bearer {}", self.token.bearer);
        let headers = [
            ("Authorization", bearer.as_str()),
            ("Content-Type", "application/json"),
        ];
        match network::call(
            "POST",
            &url,
            &headers,
            Some(body.as_bytes()),
            self.limits.wait(),
        ) {
            Ok(reply) => self.answered(entries, &reply),
            Err(error) => Sent::Stayed(Stayed {
                why: format!("Yard Server did not answer: {error}"),
                mark: "no-answer".to_owned(),
            }),
        }
    }

    /// What the batch of `entries` came to by `reply`, the answer to it.
    fn answered(&self, entries: &[Entry], reply: &network::Reply) -> Sent {
        let (status, body) = (reply.status, reply.body.as_slice());
        match status {
            200 => match batch_answer::read(body) {
                Some(answer) => Sent::Went(settle(self.outbox, entries, &answer)),
                None => Stayed::answered(
                    status,
                    body,
                    "Yard Server answered the batch with 200, but its answer does not read"
                        .to_owned(),
                ),
            },
            413 if entries.len() > 1 => Sent::TooLarge,
            400 | 413 => self.refused_whole(entries, status, body),
            429 | 503 => match reply.retry_after.as_deref().and_then(|v| self.time_of(v)) {
                Some(time) => Sent::ComeBack(time),
                None => Stayed::answered(status, body, refusal(status, body)),
            },
            401 if code(body).as_deref() == Some(own_code(status)) => {
                Sent::TokenRefused(self.token_refused(status, body))
            }
            _ => Stayed::answered(status, body, refusal(status, body)),
        }
    }

    /// The failure of the token, which Yard Server refused with `status` and `body`: where a kept
    /// sign-in gave it, one of the sign-in, which says what signs in again.
    fn token_refused(&self, status: u16, body: &[u8]) -> Failed {
        match self.token.sign_in {
            Some(sign_in) => Failed::sign_in(
                format!(
                    "Yard Server refused the sign-in to {} with {status} `{}`: {KEPT_LOGIN} signs \
                     in to it again",
                    Escaped(&sign_in.remote),
                    own_code(status)
                ),
                vec![sign_in.client.clone()],
            ),
            None => Failed::yard_server(refusal(status, body)),
        }
    }

    /// Moves `entries` into `dead/` where `body`, answered with `status`, is Yard Server's own
    /// refusal of their batch for good.
    fn refused_whole(&self, entries: &[Entry], status: u16, body: &[u8]) -> Sent {
        let expected = own_code(status);
        if code(body).as_deref() != Some(expected) {
            let why = format!(
                "the batch was answered {status} by something that is not Yard Server: the answer \
                 carries no code `{expected}`"
            );
            return Stayed::answered(status, body, why);
        }
        let reason = format!("{status} {expected}");
        let mut settled = Settled::default();
        for entry in entries {
            bury(self.outbox, entry, &reason, &mut settled);
        }
        Sent::Went(settled)
    }

    /// The time the `Retry-After` `value` names, at most [`MOST_PAUSE`] away, where it reads as one
    /// that can be dated.
    fn time_of(&self, value: &str) -> Option<u64> {
        let now = self.limits.now();
        let seconds = crate::connect::remote::retry_after(value, now)?.min(MOST_PAUSE);
        Some(now.saturating_add(seconds)).filter(|time| Time::from_unix_seconds(*time).is_ok())
    }
}

/// Settles each of `entries` by the outcome `answer` gives its version.
fn settle(outbox: &Outbox, entries: &[Entry], answer: &BTreeMap<String, Outcome>) -> Settled {
    let mut settled = Settled::default();
    let mut unsettled = Vec::new();
    for entry in entries {
        match answer.get(&entry.key) {
            Some(Outcome::Stored | Outcome::Held) => match outbox.remove(slice::from_ref(entry)) {
                Ok(()) => settled.sent += 1,
                Err(error) => settled.failed.push(Failed::outbox(format!(
                    "the outbox could not drop {}: {error}",
                    file(outbox, entry)
                ))),
            },
            Some(Outcome::Conflict) => bury(outbox, entry, "conflict", &mut settled),
            Some(Outcome::Refused(code)) => {
                bury(outbox, entry, &format!("refused {code}"), &mut settled);
            }
            Some(Outcome::Later(code)) => settled.later.push((entry.key.clone(), code.clone())),
            Some(Outcome::Unknown) | None => unsettled.push(entry.key.as_str()),
        }
    }
    if !unsettled.is_empty() {
        settled.failed.push(Failed::yard_server(format!(
            "Yard Server's answer gives no outcome this `loft` knows for version {}",
            unsettled.join(", ")
        )));
    }
    settled
}

/// Moves `entry` into `dead/` with `reason`, counting it in `settled`.
fn bury(outbox: &Outbox, entry: &Entry, reason: &str, settled: &mut Settled) {
    match outbox.bury(entry, reason) {
        Ok(moved) => settled.dead += usize::from(moved),
        Err(error) => settled.failed.push(Failed::outbox(format!(
            "the outbox could not move {} into dead/: {error}",
            file(outbox, entry)
        ))),
    }
}

/// The path of `entry`'s file.
fn file(outbox: &Outbox, entry: &Entry) -> String {
    outbox.path_of(entry).display().to_string()
}

/// The code of a problem document.
fn code(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|problem| problem["code"].as_str().map(str::to_owned))
}

/// A refusal of Yard Server's: its status, and its code where it is a problem document.
fn refusal(status: u16, body: &[u8]) -> String {
    match code(body) {
        Some(code) => format!("Yard Server refused the batch with {status} `{code}`"),
        None => format!("Yard Server answered the batch with {status}"),
    }
}
