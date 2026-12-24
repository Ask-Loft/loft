//! The Yard Servers that wait for a new sign-in, for whoever tells the person: those whose last
//! run, as `~/.yard/flush.json` records it, failed because the kept sign-ins were refused, while
//! the machine still keeps each of them. It asks nobody and takes no lock.

use yardlog_store::home::Home;

use super::{addresses, record};
use crate::connect::remote::signins::{self, Companion};

/// A Yard Server that waits for a new sign-in.
pub struct Awaiting {
    pub endpoint: String,
    /// The kept sign-ins that were refused, in the order of their remotes' addresses.
    pub refused: Vec<Companion>,
}

/// Each Yard Server that waits for a new sign-in, in the order of their addresses. One signed in to
/// again, or whose sign-in was removed, waits no longer, though no run has replaced its record yet.
/// The kept sign-ins are read only where a record names a refused one.
pub fn awaiting(home: &Home) -> Vec<Awaiting> {
    let mut records = record::read_all(home);
    records.retain(|_, last| !last.refused_clients.is_empty());
    if records.is_empty() {
        return Vec::new();
    }
    let Ok(file) = signins::file() else {
        return Vec::new();
    };
    let mut covering = addresses::covering(&file);
    records
        .into_iter()
        .filter_map(|(endpoint, last)| {
            let mut refused = covering.remove(&endpoint)?;
            let clients = &last.refused_clients;
            let kept = |client: &String| refused.iter().any(|one| one.client == *client);
            if !clients.iter().all(kept) {
                return None;
            }
            refused.retain(|one| clients.contains(&one.client));
            Some(Awaiting { endpoint, refused })
        })
        .collect()
}
