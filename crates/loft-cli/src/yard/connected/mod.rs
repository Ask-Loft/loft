//! Connected mode: `loft yard flush`, which sends the outbox's versions to Yard Server,
//! `loft yard backfill`, which puts what Yard Log held before into the outbox, and
//! `loft yard status`, which says whether versions leave the machine; and `mode`, which says
//! whether connected mode is on for a tree.

pub mod backfill;
pub mod flush;
pub mod mode;
pub mod status;
