//! The fields of an Assembly's intent in the files: `aims`, `keeps`, `leavesOut` and `split`, each
//! written where the intent holds any, and `size`, written where the intent holds one.

use loft_common::yaml::{Node, Out};

use super::acts::{Field, optional, text, texts, token};
use super::reader::{Fields, Read, at};
use crate::record::intent::{Intent, Reach, Reasoned, Size, SizeSource, Sizing, SubPlan};

pub(super) fn write(fields: &mut Vec<Field>, intent: &Intent) {
    write_reasoned(fields, "aims", "aim", &intent.aims);
    texts(fields, "keeps", &intent.keeps);
    write_reasoned(fields, "leavesOut", "what", &intent.leaves_out);
    if let Some(sizing) = &intent.size {
        fields.push(("size", write_sizing(sizing)));
    }
    if !intent.split.is_empty() {
        let items = intent.split.iter().map(write_sub_plan).collect();
        fields.push(("split", Out::Sequence(items)));
    }
}

pub(super) fn read(fields: &mut Fields<'_>) -> Read<Intent> {
    Ok(Intent {
        aims: read_reasoned(fields, "aims", "aim")?,
        keeps: fields.texts("keeps")?,
        leaves_out: read_reasoned(fields, "leavesOut", "what")?,
        size: fields.get("size").map(read_sizing).transpose()?,
        split: (fields.list("split")?.iter())
            .map(read_sub_plan)
            .collect::<Read<_>>()?,
    })
}

/// The list `name`, where it holds any: each item's words as `what`, and its reason.
pub(super) fn write_reasoned(
    fields: &mut Vec<Field>,
    name: &'static str,
    what: &'static str,
    list: &[Reasoned],
) {
    if list.is_empty() {
        return;
    }
    let items = (list.iter())
        .map(|item| {
            let mut entry = vec![(what, text(&item.what))];
            optional(&mut entry, "because", item.because.as_ref());
            Out::Mapping(entry)
        })
        .collect();
    fields.push((name, Out::Sequence(items)));
}

pub(super) fn read_reasoned(
    fields: &mut Fields<'_>,
    name: &'static str,
    what: &'static str,
) -> Read<Vec<Reasoned>> {
    let read = |node| {
        let mut entry = Fields::of(node)?;
        let item = Reasoned {
            what: entry.text(what)?,
            because: entry.optional_text("because")?,
        };
        entry.finish()?;
        Ok(item)
    };
    fields.list(name)?.iter().map(read).collect()
}

fn write_sizing(sizing: &Sizing) -> Out {
    let mut fields = vec![
        ("size", token(sizing.size.as_str())),
        ("source", token(sizing.source.as_str())),
    ];
    if let Some(reach) = &sizing.reach {
        let figures = [
            ("features", Some(reach.features)),
            ("requirements", Some(reach.requirements)),
            ("criteria", reach.criteria),
            ("parts", Some(reach.parts)),
            ("tasks", Some(reach.tasks)),
        ];
        let figures = (figures.into_iter())
            .filter_map(|(name, figure)| Some((name, Out::Integer(u64::from(figure?)))))
            .collect();
        fields.push(("reach", Out::Mapping(figures)));
    }
    Out::Mapping(fields)
}

/// A size, where it came from and its reach, which only a size the split gave leaves out.
fn read_sizing(node: &Node) -> Read<Sizing> {
    let mut fields = Fields::of(node)?;
    let size = fields.word("size", Size::parse)?;
    let source = fields.word("source", SizeSource::parse)?;
    let reach = if source == SizeSource::Split {
        fields.get("reach").map(read_reach).transpose()?
    } else {
        Some(read_reach(fields.required("reach")?)?)
    };
    fields.finish()?;
    Ok(Sizing {
        size,
        source,
        reach,
    })
}

/// A reach, whose criteria a reach an earlier `loft` recorded leaves out.
fn read_reach(node: &Node) -> Read<Reach> {
    let mut figures = Fields::of(node)?;
    let reach = Reach {
        features: figure(&mut figures, "features")?,
        requirements: figure(&mut figures, "requirements")?,
        criteria: optional_figure(&mut figures, "criteria")?,
        parts: figure(&mut figures, "parts")?,
        tasks: figure(&mut figures, "tasks")?,
    };
    figures.finish()?;
    Ok(reach)
}

/// The whole number `name` of a reach.
fn figure(fields: &mut Fields<'_>, name: &'static str) -> Read<u32> {
    let position = fields.position;
    let figure = fields.integer(name)?;
    u32::try_from(figure).map_err(|_| at(position, format!("`{name}` is too large")))
}

/// The whole number `name` of a reach, where the reach holds it.
fn optional_figure(fields: &mut Fields<'_>, name: &'static str) -> Read<Option<u32>> {
    let position = fields.position;
    let figure = fields.optional_integer(name)?;
    let too_large = |_| at(position, format!("`{name}` is too large"));
    figure.map(u32::try_from).transpose().map_err(too_large)
}

fn write_sub_plan(planned: &SubPlan) -> Out {
    let mut entry = Vec::new();
    optional(&mut entry, "name", planned.name.as_ref());
    let numbers = |numbers: &[u32]| {
        let numbers = numbers
            .iter()
            .map(|number| Out::Integer(u64::from(*number)));
        Out::Sequence(numbers.collect())
    };
    if !planned.aims.is_empty() {
        entry.push(("aims", numbers(&planned.aims)));
    }
    if let Some(size) = planned.size {
        entry.push(("size", token(size.as_str())));
    }
    if !planned.waits_on.is_empty() {
        entry.push(("waitsOn", numbers(&planned.waits_on)));
    }
    optional(&mut entry, "hiddenBy", planned.hidden_by.as_ref());
    Out::Mapping(entry)
}

fn read_sub_plan(node: &Node) -> Read<SubPlan> {
    let mut fields = Fields::of(node)?;
    let numbered = |whose: &'static str| {
        move |node: &Node| {
            let number = super::reader::scalar(node)?;
            (number.parse::<u32>().ok())
                .filter(|number| *number > 0)
                .ok_or_else(|| at(node.position, format!("`{number}` is no {whose}'s number")))
        }
    };
    let planned = SubPlan {
        name: fields.optional_text("name")?,
        aims: (fields.list("aims")?.iter())
            .map(numbered("aim"))
            .collect::<Read<_>>()?,
        size: fields.optional_word("size", Size::parse)?,
        waits_on: (fields.list("waitsOn")?.iter())
            .map(numbered("sub-assembly"))
            .collect::<Read<_>>()?,
        hidden_by: fields.optional_text("hiddenBy")?,
    };
    fields.finish()?;
    Ok(planned)
}
