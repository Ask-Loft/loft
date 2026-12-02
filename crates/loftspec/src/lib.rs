//! The Loft Specification Format: document model, identity, canonical bytes, hashing and
//! conversion from the v1 export. This crate performs no I/O.

pub mod canonical;
pub mod identity;
pub mod ids;
pub mod kind;
pub mod paths;
pub mod slug;

pub mod base;
pub mod change;
pub mod codec;
pub mod compare;
pub mod inspect;
pub mod interop;
pub mod model;

/// The identifier a manifest names for this format, versioned with the text form it describes.
pub const FORMAT: &str = "loftspec/1";
