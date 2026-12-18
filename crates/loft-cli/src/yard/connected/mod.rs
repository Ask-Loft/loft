//! Connected mode: `loft yard flush`, which sends the outbox's versions to Yard Server, and
//! `loft yard status`, which says whether they leave the machine.

pub mod flush;
pub mod status;
