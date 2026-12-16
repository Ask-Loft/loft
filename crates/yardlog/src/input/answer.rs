//! The fields of a spec diff's answer, as an agent writes them in a batch. A part given empty is
//! told from one left out, as an intent's is.

use serde_json::Value;

use super::fields::Fields;
use crate::record::answer::{Answer, Met};
use crate::record::intent::Reasoned;

/// The parts of an answer a batch gives; a part is `None` where the agent left its field out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerInput {
    pub answers: Option<Vec<Met>>,
    pub open: Option<Vec<Reasoned>>,
}

impl AnswerInput {
    /// The answer it makes of `held`, the one Yard Log holds: each part it leaves out is the one
    /// held.
    #[must_use]
    pub fn over(&self, held: Option<&Answer>) -> Answer {
        let held = held.cloned().unwrap_or_default();
        Answer {
            answers: self.answers.clone().unwrap_or(held.answers),
            open: self.open.clone().unwrap_or(held.open),
        }
    }

    /// The field of each part it gives, in the order they are written.
    #[must_use]
    pub fn given(&self) -> Vec<&'static str> {
        [
            ("answers", self.answers.is_some()),
            ("open", self.open.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, is_given)| is_given.then_some(field))
        .collect()
    }
}

impl Fields<'_> {
    pub(super) fn answer(&mut self) -> AnswerInput {
        AnswerInput {
            answers: self.met(),
            open: self.reasoned("open", "what"),
        }
    }

    /// The list `answers`: for each point, by its number, the nodes that meet it.
    fn met(&mut self) -> Option<Vec<Met>> {
        let items = self.given("answers").then(|| self.list("answers"))??;
        let mut list = Vec::new();
        for item in items {
            let Value::Object(map) = item else {
                self.fault(
                    "answers",
                    "holds an item that is not a mapping of `to`, `metBy` and `because`",
                );
                continue;
            };
            let mut entry = Fields::new(map, self.block.clone());
            list.push(Met {
                to: entry.number("to"),
                met_by: entry.keys("metBy"),
                because: entry.optional_text("because"),
            });
            let faults = entry.finish();
            self.adopt("answers", faults);
        }
        Some(list)
    }
}
