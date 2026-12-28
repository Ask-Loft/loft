//! `loft yard wait` (the Wait for the answers Feature): returns once a submission is no longer
//! open, with the answers and outcomes of its blocks, or `pending` once its timeout passes. A
//! comment of the person's on one of its blocks returns it sooner, `commented`, with the comments
//! no wait returned to the agent yet, and leaves the submission open (the Feature "Comment on a
//! block that waits"). It holds the submission's lease for as long as it runs, so that one agent
//! at a time waits on it; the main agent of another session takes up a submission whose session
//! stopped by waiting on it. It reads Yard Log every 250 milliseconds and changes it only to
//! record a take-up. With `--heartbeat` a wait that ends with the submission open records its
//! session as heard before it lets go of the lease, for a host whose adapter sends no beat, so
//! that the submission stays the session's own until it waits again; one whose beat cannot be
//! saved ends all the same, since the submission is still open. The Claude Yard hook watches a
//! plan the same way, without the lease, taking nothing up, returning no comment and sending no
//! beat.

use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock;

use loft_ports::lock::Locked;
use serde_json::{Value, json};
use yardlog::actor::identity::session_key;
use yardlog::log::Submission;
use yardlog::query::{self, State};
use yardlog::write::respond::Refused;
use yardlog::{Agent, Key, SubmissionKey, YardLog};
use yardlog_store::home::Home;
use yardlog_store::{Held, YardStoreError};

use super::change::refusal;
use crate::finish::Finished;
use crate::yard::args::WaitArgs;
use crate::yard::branch::{Branch, Unapplied, log_of, revision_of};
use crate::yard::caller::{Admit, Caller, Continuations};
use comments::Comments;

mod comments;
use crate::yard::failure::{self, Failure};
use crate::yard::now;
use crate::yard::page::render;
use crate::yard::page::sessions;
use crate::yard::page::standing::{Standing, standing};
use crate::yard::working_tree::{Follows, sent_to, target};

pub const SCHEMA: &str = "loft-yard-wait/3";

/// The longest one wait lasts, within the ten minutes a host command may run.
pub const LONGEST: u64 = 540;

/// How often a wait reads Yard Log.
const EVERY: Duration = Duration::from_millis(250);

/// How often a wait asks git whether the base branch came to hold its Yard Log, as a merge of
/// its branch makes it: a few git calls a minute, however long the wait.
const MERGE_EVERY: Duration = Duration::from_secs(5);

/// How long a wait goes on trying for a lease that no wait has named itself as holding: a wait
/// names itself just after it takes the lease, and a process outside Loft may hold it a moment.
const UNNAMED: Duration = Duration::from_secs(2);

/// The longest a wait that ends pending waits for the lock on the times sessions were heard.
const HEARD_WITHIN: Duration = Duration::from_secs(5);

/// How often a wait tries for such a lease meanwhile.
const LEASE_AGAIN: Duration = Duration::from_millis(50);

/// Waits for the agent that `args` name, for as long as `admit` lets it act.
pub fn run(root: &Path, args: WaitArgs, admit: Admit) -> Finished {
    let as_json = args.output.json();
    let waited = waiting(root, args, Lease::Take(admit));
    failure::end(SCHEMA, as_json, waited, |outcome, fields| {
        format!(
            "Submission {} is {outcome}; Yard Log at revision {}",
            fields["submission"].as_str().unwrap_or_default(),
            fields["revision"]
        )
    })
}

/// Whether a wait holds its submission's lease.
#[derive(Clone, Copy)]
enum Lease {
    /// An agent's wait: it holds the lease, and may take the submission up, while the agent is
    /// admitted as a caller.
    Take(Admit),
    /// A watch beside the agent's own wait: it takes no lease and takes nothing up.
    Leave,
}

/// Waits on the submission as `loft yard wait` does, without its lease: the Claude Yard hook
/// watches a plan this way, so that the agent's own wait on it is never refused.
pub(in crate::yard) fn watch(dir: &Path, args: WaitArgs) -> Result<(&'static str, Value), Failure> {
    waiting(dir, args, Lease::Leave)
}

fn waiting(dir: &Path, args: WaitArgs, lease: Lease) -> Result<(&'static str, Value), Failure> {
    let submission = Key::parse(&args.submission)
        .map(SubmissionKey::new)
        .map_err(|error| Failure::Usage(format!("--submission: {error}")))?;
    let timeout = Duration::from_secs(args.timeout.min(LONGEST));
    let clock = crate::yard::clock();
    let started = clock.elapsed();
    let deadline = started + timeout;
    let named = args.writer.tree.clone();
    let heartbeat = args.heartbeat;
    let caller = Caller::new(&args.writer.into());
    let dir = match named {
        Some(named) => target(dir, Some(&named), caller.agent.as_ref(), Follows::Directory)?,
        None => sent_to(dir, caller.agent(), |log| {
            log.submission(submission).is_some()
        })?,
    };
    let branch = Branch::locate(&dir, args.beyond)?;
    let home = Home::from_env();
    let at = now()?;
    let agent = caller.agent().clone();
    let settler = agent.clone();
    let held = branch.open(at, || Ok(yardlog::Actor::Agent(settler)))?;
    let held = crate::yard::session::carry_on::carry_on(&branch, held, &agent, at)?;
    let closed_by_merge = branch.merged(&held)?;
    let waiter = Waiter {
        branch: &branch,
        key: submission,
        agent,
        home,
        lease,
    };
    waiter.may_wait(&held)?;
    let (leased, taken_up) = match lease {
        Lease::Take(_) => {
            let (held, taken_up) = waiter.hold(at)?;
            (Some(held), taken_up)
        }
        Lease::Leave => (None, false),
    };
    let (outcome, mut fields) = waiter.until(clock, deadline, closed_by_merge)?;
    // A comment leaves the submission open, as a timeout does: the agent waits on it again.
    if heartbeat && leased.is_some() && matches!(outcome, "pending" | "commented") {
        waiter.beat()?;
    }
    // Only now may another session's wait take the lease, which then finds this one just heard.
    drop(leased);
    fields["takenUp"] = json!(taken_up);
    fields["waited"] = json!(clock.elapsed().saturating_sub(started).as_secs());
    Ok((outcome, fields))
}

/// A wait on one submission by the calling agent.
struct Waiter<'a> {
    branch: &'a Branch,
    key: SubmissionKey,
    agent: Agent,
    home: Option<Home>,
    lease: Lease,
}

impl Waiter<'_> {
    /// Refuses the wait once its caller is one no longer, as when its conversation ends meanwhile.
    fn admitted(&self) -> Result<(), Failure> {
        match self.lease {
            Lease::Take(admit) => admit(&self.agent.host, &self.agent.session),
            Lease::Leave => Ok(()),
        }
    }

    /// Reads Yard Log every [`EVERY`] until the submission is no longer open or `deadline`
    /// passes, and asks git every [`MERGE_EVERY`] whether the base branch came to hold Yard Log;
    /// gives the outcome and the submission's blocks. Refused where Yard Log leaves the tree, and
    /// where the calling agent is no longer admitted.
    fn until(
        &self,
        clock: &impl Clock,
        deadline: Duration,
        mut merged: bool,
    ) -> Result<(&'static str, Value), Failure> {
        let mut checked = clock.elapsed();
        let mut last: Option<Held> = None;
        let mut failed = false;
        // Only a wait that holds the lease returns comments, and only where the machine keeps
        // what was returned to each agent.
        let mut comments = match (self.lease, &self.home) {
            (Lease::Take(_), Some(home)) => Some(Comments::new(home, self.key)),
            _ => None,
        };
        loop {
            self.admitted()?;
            // A look that fails while Yard Log leaves the tree is looked again at the next tick,
            // which finds it gone; a second failure in a row stands.
            match self.look(&mut last) {
                Ok(()) => failed = false,
                Err(_) if !self.branch.store.folder().exists() => {
                    return Err(self.vanished());
                }
                Err(error) if failed => return Err(error.into()),
                Err(_) => {
                    failed = true;
                    clock.wait(EVERY.min(deadline.saturating_sub(clock.elapsed())));
                    continue;
                }
            }
            let held = last.as_ref().expect("Yard Log was read above");
            let Some((log, found)) =
                log_of(held).and_then(|log| Some((log, log.submission(self.key)?)))
            else {
                return Err(self.refused(held, self.gone()));
            };
            if !merged && !log.is_closed() && clock.elapsed().saturating_sub(checked) >= MERGE_EVERY
            {
                checked = clock.elapsed();
                merged = self.branch.closed_by_merge(log)?;
            }
            let due = clock.elapsed() >= deadline;
            if let Some(ended) = self.ended(log, found, (merged, due), comments.as_mut())? {
                return Ok(ended);
            }
            clock.wait(EVERY.min(deadline.saturating_sub(clock.elapsed())));
        }
    }

    /// The outcome and the result, where the wait ends at this look: once Yard Log is closed, as
    /// a merge of its branch closes it, or the submission no longer open; otherwise as
    /// [`Self::open`] gives it.
    fn ended(
        &self,
        log: &YardLog,
        found: &Submission,
        (merged, due): (bool, bool),
        comments: Option<&mut Comments>,
    ) -> Result<Option<(&'static str, Value)>, Failure> {
        let outcome = if log.is_closed() || merged {
            "closed"
        } else {
            match query::state_of(log, found) {
                State::Answered => "answered",
                State::Withdrawn => "withdrawn",
                State::Open => return self.open(log, found, due, comments),
            }
        };
        if let Some(comments) = comments {
            comments.forget(log, found);
        }
        Ok(Some((outcome, self.fields(log, found))))
    }

    /// Where the submission is still open: `commented`, with the person's comments that no wait
    /// returned to the agent yet, `pending` once the wait is `due`, and nothing otherwise.
    fn open(
        &self,
        log: &YardLog,
        found: &Submission,
        due: bool,
        comments: Option<&mut Comments>,
    ) -> Result<Option<(&'static str, Value)>, Failure> {
        let returned = match comments {
            Some(comments) => comments.unreturned(log, found, &self.agent)?,
            None => Vec::new(),
        };
        if returned.is_empty() {
            return Ok(due.then(|| ("pending", self.fields(log, found))));
        }
        let mut fields = self.fields(log, found);
        fields["comments"] = Value::Array(returned);
        Ok(Some(("commented", fields)))
    }

    /// Whether the calling agent may wait on the submission as Yard Log holds it, and must take
    /// it up to: refused where it may not, or where Yard Log does not hold it.
    fn may_wait(&self, held: &Held) -> Result<bool, Failure> {
        let found = log_of(held).and_then(|log| log.submission(self.key));
        let Some(found) = found else {
            let message = format!("Yard Log holds no submission {}", self.key);
            return Err(self.refused(held, failure::error("no-submission", &message)));
        };
        let continuations = Continuations::read(self.home.as_ref())?;
        let at = now()?;
        match standing(found, &self.agent, &continuations, self.home.as_ref(), at)? {
            Standing::Own => Ok(false),
            Standing::TakeUp => Ok(true),
            Standing::Refused(error) => Err(self.refused(held, error)),
        }
    }

    /// Records the calling session as heard now, at the end of the wait, where it can. Refused only
    /// where the caller is admitted no longer, whether or not the beat was saved.
    fn beat(&self) -> Result<(), Failure> {
        let at = now()?;
        if let Some(home) = &self.home {
            let key = session_key(&self.agent.host, &self.agent.session);
            let until = crate::yard::clock().elapsed() + HEARD_WITHIN;
            // A beat that is not saved leaves the submission open to be waited on again.
            let _ = sessions::heard_if(home, &key, Some(until), || self.admitted().map(|()| at));
        }
        self.admitted()
    }

    /// Takes the submission's lease, then takes the submission up where it is another session's
    /// and still open to take up; gives the lease and whether it took the submission up.
    fn hold(&self, at: yardlog::Time) -> Result<(Locked, bool), Failure> {
        let lease = self.lease()?;
        self.admitted()?;
        // How the caller stood before it had the lease says nothing now: another wait may have
        // taken the submission up meanwhile, the caller's own included, or the wait of the
        // session that sent it may have ended and told that the session still runs.
        let held = self.still_held()?;
        let taken_up = self.may_wait(&held)? && self.take_up(at)?;
        Ok((lease, taken_up))
    }

    /// Yard Log as it holds the submission now, refused where it left the tree since it was read.
    /// A read that fails while it leaves the tree is made again, as [`Self::until`] looks again.
    fn still_held(&self) -> Result<Held, Failure> {
        let store = &self.branch.store;
        let held = store.read().or_else(|_| {
            crate::yard::clock().wait(EVERY);
            store.read()
        });
        match held {
            Ok(held) if log_of(&held).is_none_or(|log| log.submission(self.key).is_none()) => {
                Err(self.refused(&held, self.gone()))
            }
            Err(_) if !store.folder().exists() => Err(self.vanished()),
            held => Ok(held?),
        }
    }

    /// The submission's lease, refused, naming who holds it, where another wait does. A lease
    /// held by none that named itself is tried again for [`UNNAMED`] before it is refused.
    fn lease(&self) -> Result<Locked, Failure> {
        let store = &self.branch.store;
        let holder = render::actor(&yardlog::Actor::Agent(self.agent.clone()));
        let bytes = serde_json::to_vec(&holder).expect("a JSON value serializes");
        let clock = crate::yard::clock();
        let began = clock.elapsed();
        loop {
            if let Some(lease) = store.lease_as(self.key, &bytes)? {
                return Ok(lease);
            }
            let named = store
                .lease_holder(self.key)?
                .filter(|named| !named.is_empty());
            if named.is_some() || clock.elapsed().saturating_sub(began) >= UNNAMED {
                return Err(self.leased(&named.unwrap_or_default())?);
            }
            clock.wait(LEASE_AGAIN);
        }
    }

    /// The refusal of a wait whose lease another holds, naming the `holder` it recorded.
    fn leased(&self, holder: &[u8]) -> Result<Failure, Failure> {
        let holder = serde_json::from_slice::<Value>(holder).unwrap_or(Value::Null);
        let message = format!(
            "another wait holds the lease on submission {}: {}",
            self.key,
            holder_text(&holder)
        );
        let held = self.branch.store.read()?;
        Ok(self.refused(&held, failure::error("leased", &message)))
    }

    /// Records that the calling main agent took the submission up, and whether it still was
    /// open to take up.
    fn take_up(&self, at: yardlog::Time) -> Result<bool, Failure> {
        let taken = self.branch.update(|current| {
            // Gone from the tree since it was read: nothing is taken up, and the wait says so.
            let mut log = current.ok_or(Unapplied::Refused(None))?;
            let taken = match yardlog::write::respond::take_up(
                &mut log,
                self.key,
                self.agent.clone(),
                at,
            ) {
                Ok(_) => true,
                // Answered, withdrawn or closed since: the wait returns that instead.
                Err(Refused::NotOpen { .. } | Refused::Closed) => false,
                Err(refused) => return Err(Unapplied::Refused(Some(refused))),
            };
            Ok((log, taken))
        })?;
        match taken {
            Ok(taken) => Ok(taken),
            Err(None) => Ok(false),
            Err(Some(refused)) => {
                let held = self.branch.store.read()?;
                Err(self.refused(&held, refusal(&refused)))
            }
        }
    }

    /// Reads Yard Log into `last`: the root alone where the root is the one last read, since
    /// every write of Yard Log rewrites its root, and the whole of it otherwise.
    fn look(&self, last: &mut Option<Held>) -> Result<(), YardStoreError> {
        let unchanged = match last.as_ref().and_then(log_of) {
            Some(log) => matches!(
                self.branch.store.read_root()?,
                Some(Ok(root)) if root == log.root
            ),
            None => false,
        };
        if !unchanged {
            *last = Some(self.branch.store.read()?);
        }
        Ok(())
    }

    fn gone(&self) -> Value {
        let message = format!(
            "the Yard Log of `{}` is no longer in the tree, as after a checkout of another branch",
            self.branch.store.branch()
        );
        failure::error("gone", &message)
    }

    /// A look that failed because Yard Log left the tree while it was read, refused as gone.
    fn vanished(&self) -> Failure {
        let mut fields = self.branch.fields(0);
        fields["submission"] = json!(self.key.to_string());
        Failure::Refused {
            fields,
            errors: vec![self.gone()],
        }
    }

    fn refused(&self, held: &Held, error: Value) -> Failure {
        let mut fields = self.branch.fields(revision_of(held));
        fields["submission"] = json!(self.key.to_string());
        Failure::Refused {
            fields,
            errors: vec![error],
        }
    }

    /// The result: where it acted, the revision, and the submission's blocks with their answers
    /// and outcomes.
    fn fields(&self, log: &YardLog, found: &Submission) -> Value {
        let mut fields = self.branch.fields(log.root.revision);
        fields["submission"] = json!(self.key.to_string());
        fields["blocks"] = render::blocks(log, &found.blocks);
        fields
    }
}

/// The wait that holds a lease, for a person: its session and agent.
fn holder_text(holder: &Value) -> String {
    let session = holder["session"].as_str().unwrap_or("an unknown session");
    match (holder["agent"].as_str(), holder["agentType"].as_str()) {
        (Some(id), Some(kind)) => format!("{kind} {id} of session {session}"),
        _ => format!("session {session}"),
    }
}
