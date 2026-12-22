//! The Loft mod's observations, relayed by `loft yard claude hook --observations` (the Claude
//! Yard hook Feature): a batch is read whole, each observation becomes the events the Yard
//! translator makes of it, and those events alone are posted to the verified page server, which
//! the relay reports as done only once the server accepts them. Nothing is posted of a batch any
//! observation of which is refused, and the refusal names each ([`refusal`]), nor of one that
//! gives a field twice, itself or in any object within it. An observation whose event the server
//! rejects for good ([`receipt`]) is named too, once the others are posted.
//!
//! The mod sends a batch the server did not take again, with what it observed since, and it comes
//! to the same events ([`kept`]). Each event takes the observation's id, and the first the
//! session's observations come to after one the mod dropped observations before says how many it
//! dropped. The translator judges no observation: the command hooks judged its calls.
//!
//! A session is served from the first of its observations made where Loft is used, and from then
//! on wherever it moves, until it ends or starts again under its id: the page server is to hear
//! of a request it cannot count, too, or it would measure the next one against an earlier one.

mod batch;
mod kept;
mod refusal;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::UNPOSTED;
use super::store::{OBSERVED, Store};
use crate::yard::failure::Failure;
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::hosts::translator::{self, Observation};
use crate::yard::page::post;
use batch::Item;
use kept::Kept;
pub use refusal::Refused;

/// Why a batch is refused where no home is known.
const UNKEPT: &str = "no home directory keeps Yard's files";

/// Why a batch is refused in which any object gives a field twice, in words that hold none of it.
const TWICE: &str = "the batch gives a field twice";

/// Why an observation is refused whose event the page server would reject however often it is sent.
const NEVER: &str = "the Yard server did not accept it, and never will: \
    its event cannot be read, or its id was used for another event";

/// How long the relay waits for the page server's answer: recording waits on git and Yard Log.
const ANSWER: Duration = Duration::from_secs(30);

/// Reads the batch from `source`, translates it and posts its events to the page server that
/// runs; why it did not, where it did not.
pub fn relay(source: &Path) -> Result<(), Refused> {
    let (value, twice) = crate::yard::input::raw(source).map_err(Failure::message)?;
    if twice {
        return Err(TWICE.to_owned().into());
    }
    let (places, events): (Vec<usize>, Vec<Value>) = translated(value)?.into_iter().unzip();
    let home = Home::from_env().ok_or_else(|| UNKEPT.to_owned())?;
    if events.is_empty() {
        return Ok(());
    }
    let refused = || UNPOSTED.to_owned();
    let receipt = post::answer(&home, "/api/events", &json!(events), ANSWER).ok_or_else(refused)?;
    let Untaken { again, never } =
        receipt::untaken(&home, &events, &receipt).ok_or_else(refused)?;
    if !never.is_empty() {
        // What may yet be taken is sent again with the rest, once these are dropped.
        let places: BTreeSet<usize> = never.into_iter().map(|event| places[event]).collect();
        let invalid = places.into_iter().map(|place| (place, NEVER.to_owned()));
        return Err(Refused::Invalid(invalid.collect()));
    }
    if !again.is_empty() {
        return Err(refused().into());
    }
    Ok(())
}

/// Serves `session` no longer for where it worked before, as it ends or starts again.
pub fn release(session: &str) {
    if let Some(store) = Store::of_home() {
        kept::release(&store, session);
    }
}

/// The observations of one session in a batch, each with its place in it, and what was kept of the
/// session before.
struct Share<'a> {
    path: PathBuf,
    seen: Kept,
    items: Vec<(usize, &'a Item)>,
}

/// The events the batch `value` comes to, once it is read whole, in the observations' order, each
/// with its observation's place in the batch: those an observation came to before, else those it
/// comes to now, kept for a batch sent again.
/// One sent again as another observation under its id refuses the batch before any comes to events.
pub fn translated(value: Value) -> Result<Vec<(usize, Value)>, Refused> {
    let items = batch::read(value)?;
    let store = Store::of_home().ok_or_else(|| UNKEPT.to_owned())?;
    let shares = shares(&store, &items);
    let mut differing: Vec<(usize, String)> = shares
        .iter()
        .flat_map(|share| {
            share
                .items
                .iter()
                .filter(|(_, item)| share.seen.differs(item))
        })
        .map(|(place, _)| (*place, "the id was used for another observation".to_owned()))
        .collect();
    if !differing.is_empty() {
        differing.sort_unstable();
        return Err(Refused::Invalid(differing));
    }
    let mut out: Vec<Vec<Value>> = vec![Vec::new(); items.len()];
    let mut started = false;
    for share in shares {
        started |= !share.path.exists();
        for (place, events) in translate(&store, share)? {
            out[place] = events;
        }
    }
    // What is kept grows with the sessions, so only a session's first batch looks at the others.
    if started {
        kept::prune(&store);
    }
    let placed = out.into_iter().enumerate();
    Ok(placed
        .flat_map(|(place, events)| events.into_iter().map(move |event| (place, event)))
        .collect())
}

/// `items` by their session, leaving out a session that none was made of where Loft is used.
fn shares<'a>(store: &Store, items: &'a [Item]) -> Vec<Share<'a>> {
    let mut sessions: Vec<&str> = Vec::new();
    for item in items {
        if !sessions.contains(&item.session()) {
            sessions.push(item.session());
        }
    }
    let share = |session: &str| {
        let path = store.of_session(OBSERVED, session);
        let seen: Kept = Store::peek_at(&path);
        let mut admitted = seen.admitted();
        // Whether each of the session's callers' trees uses Loft, asked once for each caller and
        // directory: a session's stage carries Loft to directories that another's does not.
        let mut using: HashMap<(String, Option<String>), bool> = HashMap::new();
        let items: Vec<(usize, &Item)> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.session() == session)
            .filter(|(_, item)| {
                admitted = admitted
                    || *using
                        .entry(item.caller())
                        .or_insert_with(|| item.is_served());
                admitted || seen.knows(item)
            })
            .collect();
        Share { path, seen, items }
    };
    let shares = sessions.into_iter().map(share);
    shares.filter(|share| !share.items.is_empty()).collect()
}

/// The place of an observation in its batch, and the events it comes to.
type Placed = (usize, Vec<Value>);

/// The events of each of the observations `share` holds, with its place in the batch, kept in the
/// session's file.
fn translate(store: &Store, share: Share) -> Result<Vec<Placed>, String> {
    let Share { path, seen, items } = share;
    let observations: Vec<Observation> = items.iter().map(|(_, item)| item.observation()).collect();
    let held = || (Vec::new(), Vec::new());
    let prepared: Vec<_> = items
        .iter()
        .zip(&observations)
        .map(|((_, item), observation)| {
            let fresh = !seen.knows(item);
            fresh.then(|| translator::prepare(observation, seen.activity(), &held))
        })
        .collect();
    let served = prepared.iter().any(Option::is_some);
    let ids: HashSet<&str> = items.iter().map(|(_, item)| item.id()).collect();
    store.change(&path, |kept: &mut Kept| {
        if served {
            kept.admit();
        }
        let events = items
            .iter()
            .zip(prepared)
            .map(|((place, item), prepared)| Ok((*place, kept.events(item, prepared)?)))
            .collect();
        kept.batched(&ids);
        events
    })?
}
