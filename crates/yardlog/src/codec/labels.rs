//! An Assembly's labels file as text, `yardlabels/1`, and back: its format, the Assembly's key
//! and label, and each node of its approved spec diff by its key, with its label where it holds
//! one, in the order of their keys.

use loft_common::yaml::{self, Node, Out};

use super::reader::{Fields, Read, at, each, scalar};
use super::{FileError, parse};
use crate::assembly::labels::{AssemblyLabel, Bound, Labels};
use crate::record::keys::YardLogKey;

/// The labels file's name in the Assembly's folder, beside its root.
pub const LABELS: &str = "labels.yaml";

/// The format a labels file names, the only one this `loft` reads and writes.
const FORMAT: &str = "yardlabels/1";

/// Reads a labels file.
///
/// # Errors
///
/// The file is not YAML of a labels file, or names a format other than `yardlabels/1`.
pub fn read_labels(bytes: &[u8]) -> Result<Labels, FileError> {
    let node = parse(LABELS, bytes)?;
    read(&node).map_err(|error| FileError {
        file: LABELS.to_owned(),
        error,
    })
}

/// The text of a labels file.
#[must_use]
pub fn write_labels(labels: &Labels) -> String {
    let mut fields = vec![
        ("format", Out::Token(FORMAT.to_owned())),
        ("assembly", Out::Token(labels.assembly.to_string())),
        ("label", Out::Token(labels.label.to_string())),
    ];
    if !labels.nodes.is_empty() {
        let nodes = labels.nodes.iter().map(|bound| {
            let mut node = vec![("node", Out::Token(bound.node.to_string()))];
            if let Some(label) = &bound.label {
                node.push(("label", Out::Token(label.clone())));
            }
            Out::Mapping(node)
        });
        fields.push(("nodes", Out::Sequence(nodes.collect())));
    }
    yaml::write(&Out::Mapping(fields))
}

fn read(node: &Node) -> Read<Labels> {
    let mut fields = Fields::of(node)?;
    let found = fields.required("format")?;
    let format = scalar(found)?;
    if format != FORMAT {
        return Err(at(
            found.position,
            format!("`{format}` is not {FORMAT}, the labels format this `loft` reads"),
        ));
    }
    let assembly = YardLogKey::new(fields.key("assembly")?);
    let label = fields.word("label", AssemblyLabel::parse)?;
    let nodes = each(fields.list("nodes")?, |node| {
        let mut entry = Fields::of(node)?;
        let bound = Bound {
            node: entry.key("node")?,
            label: entry.optional_text("label")?,
        };
        entry.finish()?;
        Ok(bound)
    })?;
    fields.finish()?;
    Ok(Labels::new(assembly, label, nodes))
}
