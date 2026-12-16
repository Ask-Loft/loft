//! What an Assembly's intent holds beside its words: the aims the work is held to, each with its
//! reason, what the work keeps as it is and what it leaves out. Its aims and then what it keeps
//! are its points, numbered in that order from 1.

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

/// One point of an intent: an aim, with its reason, or a thing the work keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point<'a> {
    pub number: u32,
    pub words: &'a str,
    pub because: Option<&'a str>,
    /// Whether it is an aim, and not a thing the work keeps.
    pub is_aim: bool,
}

impl Intent {
    /// Its points by their numbers: its aims, then what it keeps.
    pub fn points(&self) -> impl Iterator<Item = Point<'_>> {
        let aims = (self.aims.iter()).map(|aim| (&aim.what, aim.because.as_deref(), true));
        let keeps = self.keeps.iter().map(|kept| (kept, None, false));
        (1..)
            .zip(aims.chain(keeps))
            .map(|(number, (words, because, is_aim))| Point {
                number,
                words,
                because,
                is_aim,
            })
    }
}
