//! A Java test: a method or a class, at any depth of classes, interfaces, enums and records, with
//! the annotations and modifiers written before it, which the grammar holds inside the declaration.

use tree_sitter::Node;

use super::{Candidate, canonical, each, text_of};

pub(super) fn tests<'tree>(root: Node<'tree>, text: &str) -> Vec<Candidate<'tree>> {
    let mut found = Vec::new();
    each(root, &mut |node, _| {
        if matches!(node.kind(), "method_declaration" | "class_declaration")
            && let Some(name) = node.child_by_field_name("name")
        {
            let mut candidate = Candidate::spanning(text_of(name, text).to_owned(), node);
            candidate.lines.on_demand = node
                .named_child(0)
                .filter(|child| child.kind() == "modifiers")
                .is_some_and(|modifiers| {
                    modifiers
                        .named_children(&mut modifiers.walk())
                        .any(|annotation| skips(annotation, text))
                });
            found.push(candidate);
        }
    });
    found
}

fn skips(annotation: Node<'_>, text: &str) -> bool {
    let Some(name) = annotation.child_by_field_name("name") else {
        return false;
    };
    matches!(annotation.kind(), "annotation" | "marker_annotation")
        && matches!(
            canonical::text(name, text, name.byte_range(), false).as_str(),
            "Disabled"
                | "Ignore"
                | "org . junit . Ignore"
                | "org . junit . jupiter . api . Disabled"
        )
}
