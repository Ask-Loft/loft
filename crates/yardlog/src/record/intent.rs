//! What an Assembly's intent holds beside its words: the aims the work is held to, each with its
//! reason, what the work keeps as it is and what it leaves out, the work's size, and the
//! sub-assemblies it splits into.

use crate::record::body::words;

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
    /// The work's size, where it came from and the reach it was sized by; a draft may leave it
    /// out.
    pub size: Option<Sizing>,
    /// The sub-assemblies the work splits into, in order; none where it is not split.
    pub split: Vec<SubPlan>,
}

words! {
    /// A piece of work's size, from the smallest: each but the last has bounds of reach and of
    /// days, and the last is all that lies beyond them.
    Size { Small = "S", Medium = "M", Large = "L", ExtraLarge = "XL" }
}

words! {
    /// Where a work's size came from: what earlier Assemblies of the repository took, the work's
    /// reach alone, or, for a sub-assembly, the split of its main Assembly's intent.
    SizeSource { History = "history", Reach = "reach", Split = "split" }
}

/// How far a piece of work reaches, as an agent estimates it or as shipped work's record holds
/// it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reach {
    /// The Features it adds, changes or removes.
    pub features: u32,
    /// The Requirements it adds, changes or removes.
    pub requirements: u32,
    /// The criteria it adds, changes or removes; none where an earlier `loft` recorded the reach
    /// without them, which holds as one of no criteria.
    pub criteria: Option<u32>,
    /// The parts of the code it touches.
    pub parts: u32,
    /// The tasks it takes.
    pub tasks: u32,
}

/// A work's size with where it came from and the reach it was sized by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizing {
    pub size: Size,
    pub source: SizeSource,
    /// The reach it was sized by; none for a size a main Assembly's split gave, which sized the
    /// sub-assembly by no reach of its own.
    pub reach: Option<Reach>,
}

/// One sub-assembly as the split plans it, its number its place in the split from 1. A draft may
/// leave any of its parts out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubPlan {
    pub name: Option<String>,
    /// The numbers of the intent's aims it meets.
    pub aims: Vec<u32>,
    pub size: Option<Size>,
    /// The numbers of the sub-assemblies before it in the split whose merges it waits on before it
    /// starts, written `waitsOn`; none where it waits on none.
    pub waits_on: Vec<u32>,
    /// How its part is kept from the system's users until the main Assembly ships.
    pub hidden_by: Option<String>,
}

impl SubPlan {
    /// The fields it gives none of, as an intent names them.
    #[must_use]
    pub fn lacking(&self) -> Vec<&'static str> {
        [
            ("name", self.name.is_none()),
            ("aims", self.aims.is_empty()),
            ("size", self.size.is_none()),
            ("hiddenBy", self.hidden_by.is_none()),
        ]
        .into_iter()
        .filter_map(|(field, lacks)| lacks.then_some(field))
        .collect()
    }
}
