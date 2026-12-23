//! Connected mode: `loft yard flush`, which sends the outbox's versions to Yard Server, and
//! `loft yard status`, which says whether they leave the machine; and `mode`, which says whether
//! connected mode is on for a tree.

pub mod flush;
pub mod mode;
pub mod status;
