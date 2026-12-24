//! The fields of an Assembly's intent, as an agent writes them in a batch. A part given empty is
//! told from one left out: written again, an intent keeps only what it leaves out.

use serde_json::Value;

use super::fields::Fields;
use crate::record::intent::{Intent, Reasoned};

/// The parts of an intent a batch gives; a part is `None` where the agent left its field out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentInput {
    pub aims: Option<Vec<Reasoned>>,
    pub keeps: Option<Vec<String>>,
    pub leaves_out: Option<Vec<Reasoned>>,
}

impl IntentInput {
    /// The intent it makes of `held`, the one Yard Log holds: each part it leaves out is the one
    /// held.
    #[must_use]
    pub fn over(&self, held: Option<&Intent>) -> Intent {
        let held = held.cloned().unwrap_or_default();
        Intent {
            aims: self.aims.clone().unwrap_or(held.aims),
            keeps: self.keeps.clone().unwrap_or(held.keeps),
            leaves_out: self.leaves_out.clone().unwrap_or(held.leaves_out),
        }
    }

    /// The field of each part it gives, in the order they are written.
    #[must_use]
    pub fn given(&self) -> Vec<&'static str> {
        [
            ("aims", self.aims.is_some()),
            ("keeps", self.keeps.is_some()),
            ("leavesOut", self.leaves_out.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, is_given)| is_given.then_some(field))
        .collect()
    }
}

impl Fields<'_> {
    pub(super) fn intent(&mut self) -> IntentInput {
        IntentInput {
            aims: self.reasoned("aims", "aim"),
            keeps: self.given("keeps").then(|| self.texts("keeps")),
            leaves_out: self.reasoned("leavesOut", "what"),
        }
    }

    /// The list `name` of things said with their reasons, the words of each in `what`; `None`
    /// where the field is left out.
    pub(super) fn reasoned(
        &mut self,
        name: &'static str,
        what: &'static str,
    ) -> Option<Vec<Reasoned>> {
        let items = self.given(name).then(|| self.list(name))??;
        let mut list = Vec::new();
        for item in items {
            let Value::Object(map) = item else {
                self.fault(
                    name,
                    format!("holds an item that is not a mapping of `{what}` and `because`"),
                );
                continue;
            };
            let mut entry = Fields::new(map, self.block.clone());
            list.push(Reasoned {
                what: entry.text(what),
                because: entry.optional_text("because"),
            });
            let faults = entry.finish();
            self.adopt(name, faults);
        }
        Some(list)
    }
}
