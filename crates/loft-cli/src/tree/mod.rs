//! The commands over the tree under `spec/` and the trace file beside it, and what they share: the
//! tree opened once, the base it is compared with, specifications compared node by node and the
//! test locator. Yard reads its views through them.

pub mod base;
pub mod check;
pub mod compare;
pub mod find;
pub mod fmt;
pub mod import;
pub mod locate;
pub mod opened;
pub mod reconcile;
pub mod render;
pub mod review;
pub mod status;
pub mod terms;
pub mod verify;
