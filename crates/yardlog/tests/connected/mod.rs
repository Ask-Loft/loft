//! What connected mode sends to Yard Server and reads back: a batch of versions and its answer, an
//! outbox entry, and the records of Yard Log's passport, of the branch's position in git and of a
//! session file.

mod batch;
mod batch_answer;
mod entry;
mod passport;
mod position;
mod session_records;
