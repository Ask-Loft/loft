//! What the approval of an Assembly's spec diff holds in place of words: for each point of the
//! agreed intent the spec nodes that meet it, and what the change leaves open on purpose.

use crate::record::intent::Reasoned;
use crate::record::keys::Key;

/// How the spec diff answers one point of the intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Met {
    /// The number of the point.
    pub to: u32,
    /// The spec nodes that meet it, by their keys.
    pub met_by: Vec<Key>,
    /// How they meet it, or why no node does.
    pub because: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub answers: Vec<Met>,
    pub open: Vec<Reasoned>,
}
