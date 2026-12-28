//! What connected mode sends to Yard Server and reads back: a batch of versions and its answer, an
//! outbox entry, the cleaning of a record's texts, and the records of Yard Log's passport, of the
//! branch's position in git and of a session file, with the keys their states give.

mod batch;
mod batch_answer;
mod cleaning;
mod cleaning_ends;
mod entry;
mod passport;
mod position;
mod session_records;
mod states;
