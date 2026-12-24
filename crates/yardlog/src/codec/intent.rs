//! The fields of an Assembly's intent in the files: `aims`, `keeps` and `leavesOut`, each written
//! where the intent holds any.

use loft_common::yaml::Out;

use super::acts::{Field, optional, text, texts};
use super::reader::{Fields, Read};
use crate::record::intent::{Intent, Reasoned};

pub(super) fn write(fields: &mut Vec<Field>, intent: &Intent) {
    write_reasoned(fields, "aims", "aim", &intent.aims);
    texts(fields, "keeps", &intent.keeps);
    write_reasoned(fields, "leavesOut", "what", &intent.leaves_out);
}

pub(super) fn read(fields: &mut Fields<'_>) -> Read<Intent> {
    Ok(Intent {
        aims: read_reasoned(fields, "aims", "aim")?,
        keeps: fields.texts("keeps")?,
        leaves_out: read_reasoned(fields, "leavesOut", "what")?,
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
