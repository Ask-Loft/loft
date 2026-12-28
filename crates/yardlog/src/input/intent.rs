//! The fields of an Assembly's intent, as an agent writes them in a batch. A part given empty is
//! told from one left out: written again, an intent keeps only what it leaves out.

use serde_json::Value;

use super::fields::Fields;
use crate::record::intent::{Intent, Reach, Reasoned, Size, SizeSource, Sizing, SubPlan};

/// The parts of an intent a batch gives; a part is `None` where the agent left its field out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentInput {
    pub aims: Option<Vec<Reasoned>>,
    pub keeps: Option<Vec<String>>,
    pub leaves_out: Option<Vec<Reasoned>>,
    pub size: Option<Sizing>,
    pub split: Option<Vec<SubPlan>>,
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
            size: self.size.or(held.size),
            split: self.split.clone().unwrap_or(held.split),
        }
    }

    /// The field of each part it gives, in the order they are written.
    #[must_use]
    pub fn given(&self) -> Vec<&'static str> {
        [
            ("aims", self.aims.is_some()),
            ("keeps", self.keeps.is_some()),
            ("leavesOut", self.leaves_out.is_some()),
            ("size", self.size.is_some()),
            ("split", self.split.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, is_given)| is_given.then_some(field))
        .collect()
    }
}

/// Why an intent's size is refused: the four sizes, and the command that sizes the work.
const SIZE_THE_WORK: &str = "size the work with `loft yard assembly size`";

/// Where the size an agent gives came from: history or reach, never the split, which only a
/// sub-assembly's start records.
fn sized_by_agent(text: &str) -> Option<SizeSource> {
    SizeSource::parse(text).filter(|source| *source != SizeSource::Split)
}

impl Fields<'_> {
    pub(super) fn intent(&mut self) -> IntentInput {
        IntentInput {
            aims: self.reasoned("aims", "aim"),
            keeps: self.given("keeps").then(|| self.texts("keeps")),
            leaves_out: self.reasoned("leavesOut", "what"),
            size: self.sizing(),
            split: self.split(),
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

    /// The work's size, given whole where it is given: the size, where it came from and the
    /// reach.
    fn sizing(&mut self) -> Option<Sizing> {
        let given = self.raw("size")?;
        let Value::Object(map) = given else {
            self.fault(
                "size",
                format!("is not a mapping of `size`, `source` and `reach`: {SIZE_THE_WORK}"),
            );
            return None;
        };
        let mut fields = Fields::new(map, self.block.clone());
        let size = fields.size_of("size");
        if size.is_none() && !fields.has_fault_at("size") {
            fields.fault("size", format!("is required: {SIZE_THE_WORK}"));
        }
        let source = fields.word("source", sized_by_agent, "`history`, `reach`");
        if source.is_none() && !fields.has_fault_at("source") {
            fields.fault("source", "is required");
        }
        let reach = fields.reach();
        let faults = fields.finish();
        let clean = faults.is_empty();
        self.adopt("size", faults);
        clean.then_some(Sizing {
            size: size?,
            source: source?,
            reach: Some(reach?),
        })
    }

    /// A sub-assembly's size, which it may leave out: one of the four, or a mapping of `size`,
    /// `source` and `reach` as the intent's own `size` takes, kept as the size the mapping holds.
    /// A size in neither shape is refused, naming both.
    fn sub_size(&mut self) -> Option<Size> {
        let found = self.raw("size")?;
        let word = match found {
            Value::Object(map) => map.get("size"),
            given => Some(given),
        };
        let parsed = word.and_then(Value::as_str).and_then(Size::parse);
        if parsed.is_none() {
            let words = Size::words();
            self.fault(
                "size",
                format!(
                    "is in neither shape a sub-assembly's size takes: one of {words}, or a \
                     mapping of `size`, `source` and `reach` as the intent's `size` takes"
                ),
            );
        }
        parsed
    }

    /// A size of the four, which `name` may leave out; any other is refused, naming the four.
    fn size_of(&mut self, name: &'static str) -> Option<Size> {
        let words = Size::words();
        let found = self.raw(name)?;
        let parsed = found.as_str().and_then(Size::parse);
        if parsed.is_none() {
            self.fault(name, format!("is not one of {words}: {SIZE_THE_WORK}"));
        }
        parsed
    }

    /// The reach a size was given by: five whole numbers, each 0 or more.
    fn reach(&mut self) -> Option<Reach> {
        let Some(given) = self.raw("reach") else {
            self.fault(
                "reach",
                "is required: the Features, Requirements, criteria, parts and tasks the work \
                 reaches",
            );
            return None;
        };
        let Value::Object(map) = given else {
            self.fault(
                "reach",
                "is not a mapping of `features`, `requirements`, `criteria`, `parts` and `tasks`",
            );
            return None;
        };
        let mut fields = Fields::new(map, self.block.clone());
        let reach = Reach {
            features: fields.figure("features"),
            requirements: fields.figure("requirements"),
            criteria: Some(fields.figure("criteria")),
            parts: fields.figure("parts"),
            tasks: fields.figure("tasks"),
        };
        let faults = fields.finish();
        let clean = faults.is_empty();
        self.adopt("reach", faults);
        clean.then_some(reach)
    }

    /// The figure `name` of a reach: a whole number of 0 or more, which the reach must give.
    fn figure(&mut self, name: &'static str) -> u32 {
        if self.raw(name).is_none() {
            self.fault(name, format!("is required: {SIZE_THE_WORK}"));
            return 0;
        }
        self.count(name)
    }

    /// The sub-assemblies of the split, in order; `None` where the field is left out. A draft
    /// may leave out any part of one, but not all of them.
    fn split(&mut self) -> Option<Vec<SubPlan>> {
        let items = self.given("split").then(|| self.list("split"))??;
        let mut list = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let field = format!("split.{}", index + 1);
            let Value::Object(map) = item else {
                self.fault(
                    &field,
                    "is not a mapping of `name`, `aims`, `size` and `hiddenBy`",
                );
                continue;
            };
            let mut entry = Fields::new(map, self.block.clone());
            let planned = SubPlan {
                name: entry.optional_text("name"),
                aims: entry.numbers("aims", "aim"),
                size: entry.sub_size(),
                waits_on: entry.numbers("waitsOn", "sub-assembly"),
                hidden_by: entry.optional_text("hiddenBy"),
            };
            let faults = entry.finish();
            if faults.is_empty() && planned == SubPlan::default() {
                self.fault(
                    &field,
                    "gives none of `name`, `aims`, `size` and `hiddenBy`: give each what is known",
                );
            }
            self.adopt(&field, faults);
            list.push(planned);
        }
        Some(list)
    }

    /// The numbers the list `name` of a sub-assembly holds, each a whole number from 1: the aims it
    /// meets, or the sub-assemblies it waits on, each the number of a `whose`.
    fn numbers(&mut self, name: &'static str, whose: &str) -> Vec<u32> {
        let Some(items) = self.list(name) else {
            return Vec::new();
        };
        let mut numbers = Vec::new();
        for item in items {
            match (item.as_u64()).and_then(|number| u32::try_from(number).ok()) {
                Some(number) if number > 0 => numbers.push(number),
                _ => self.fault(name, format!("holds {item}, which is no {whose}'s number")),
            }
        }
        numbers
    }
}
