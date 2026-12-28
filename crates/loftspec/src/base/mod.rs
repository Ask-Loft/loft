//! What the model is written in: names, text, the strict YAML subset, the manifest and the
//! parts of a node's content; and the monitoring declaration, which stands beside the model.

pub mod content;
pub mod manifest;
pub mod monitoring;
pub mod names;
pub mod text;
pub(crate) mod wire;
pub mod yaml;
