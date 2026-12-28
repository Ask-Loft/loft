//! The `yardlog` format: the model of Yard Log, the record a branch keeps of how its work was
//! planned, asked about, decided and done; its records and their keys; the rules a write is held
//! to; the format's versions; its canonical YAML; and the merge of two copies. It performs no
//! I/O: a store reads and writes its files, and the clock and the actor are given to it.

pub mod actor;
pub mod assembly;
pub mod codec;
pub mod guards;
pub mod input;
pub mod log;
pub mod merge;
pub mod modes;
pub mod query;
pub mod record;
pub mod session;
pub mod stages;
pub mod strictness;
pub mod write;

pub use actor::act::{Act, Actor, Agent, Channel, Time};
pub use actor::delegate::Delegate;
pub use actor::lineage::Lineage;
pub use log::YardLog;
pub use record::format::Format;
pub use record::keys::{BlockKey, CommentKey, Handle, Key, StageKey, SubmissionKey, YardLogKey};
