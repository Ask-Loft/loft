//! What an Assembly's intent holds beside its words: the aims the work is held to, each with its
//! reason, what the work keeps as it is and what it leaves out.

/// Something said with its reason: an aim, or a thing left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reasoned {
    pub what: String,
    /// Why; a draft may leave it out.
    pub because: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Intent {
    pub aims: Vec<Reasoned>,
    pub keeps: Vec<String>,
    pub leaves_out: Vec<Reasoned>,
}
