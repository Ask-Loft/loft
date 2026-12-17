//! The fields of a spec diff's answer in the files: `answers` and `open`, each written where the
//! answer holds any.

use loft_common::yaml::Out;

use super::acts::{Field, keys, optional, token};
use super::intent::{read_reasoned, write_reasoned};
use super::reader::{Fields, Read, at};
use crate::record::answer::{Answer, Met};

pub(super) fn write(fields: &mut Vec<Field>, answer: &Answer) {
    if !answer.answers.is_empty() {
        let items = (answer.answers.iter())
            .map(|met| {
                let mut entry = vec![("to", token(&met.to))];
                keys(&mut entry, "metBy", &met.met_by);
                optional(&mut entry, "because", met.because.as_ref());
                Out::Mapping(entry)
            })
            .collect();
        fields.push(("answers", Out::Sequence(items)));
    }
    write_reasoned(fields, "open", "what", &answer.open);
}

pub(super) fn read(fields: &mut Fields<'_>) -> Read<Answer> {
    let read = |node: &loft_common::yaml::Node| {
        let mut entry = Fields::of(node)?;
        let to = entry.integer("to")?;
        let met = Met {
            to: u32::try_from(to).map_err(|_| at(node.position, "`to` is no point's number"))?,
            met_by: entry.keys("metBy")?,
            because: entry.optional_text("because")?,
        };
        entry.finish()?;
        Ok(met)
    };
    Ok(Answer {
        answers: (fields.list("answers")?.iter())
            .map(read)
            .collect::<Read<_>>()?,
        open: read_reasoned(fields, "open", "what")?,
    })
}
