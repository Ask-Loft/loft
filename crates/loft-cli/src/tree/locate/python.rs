//! A Python test: a function or a class, at any depth, with its decorators.

use tree_sitter::Node;

use super::{Candidate, each, text_of};

pub(super) fn tests(root: Node<'_>, text: &str) -> Vec<Candidate> {
    let mut found = Vec::new();
    each(root, &mut |node| {
        if matches!(node.kind(), "function_definition" | "class_definition")
            && let Some(name) = node.child_by_field_name("name")
        {
            let decorated = node
                .parent()
                .filter(|parent| parent.kind() == "decorated_definition");
            let whole = decorated.unwrap_or(node);
            let mut candidate = Candidate::spanning(text_of(name, text).to_owned(), whole);
            candidate.lines.on_demand = decorated.is_some_and(|wrapper| {
                wrapper
                    .named_children(&mut wrapper.walk())
                    .any(|child| child.kind() == "decorator" && skips(child, text))
            });
            found.push(candidate);
        }
    });
    found
}

fn skips(decorator: Node<'_>, text: &str) -> bool {
    let Some(expression) = decorator.named_child(0) else {
        return false;
    };
    let name = expression
        .child_by_field_name("function")
        .unwrap_or(expression);
    matches!(
        text_of(name, text),
        "unittest.skip" | "skip" | "pytest.mark.skip" | "mark.skip"
    )
}
