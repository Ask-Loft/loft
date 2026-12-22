//! The `loft yard` commands an agent runs on a branch's Yard Log: reading and writing it, its tasks,
//! the person's answers and the waits on them, closing it and recording a publish, an Assembly's
//! commands, and the reports of its page, its consultation and the protocol; and what a main
//! Assembly's return and its answers ask of its sub-assemblies, which those commands carry out.

pub mod answer;
pub mod assembly;
pub mod change;
pub mod close;
pub mod consultation;
pub mod continuation;
pub mod main_returns;
pub mod protocol;
pub mod published;
pub mod read;
pub mod task;
pub mod wait;
pub mod withdraw;
pub mod write;
