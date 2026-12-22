//! What connected mode sends to Yard Server and keeps until it is taken: a batch of versions,
//! `yardlog-batch/1`, Yard Server's answer to it, `yardlog-answer/1`, and an outbox entry,
//! `yardlog-outbox/1`.

pub mod answer;
pub mod batch;
pub mod entry;
