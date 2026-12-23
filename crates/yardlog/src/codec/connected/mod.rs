//! What connected mode sends to Yard Server and keeps until it is taken: a batch of versions,
//! `yardlog-batch/1`, with the cleaning of its texts, Yard Server's answer to it,
//! `yardlog-answer/1`, and an outbox entry, `yardlog-outbox/1`.

pub mod answer;
pub mod batch;
pub mod cleaning;
pub mod entry;
