//! A Python test: a function or a class, at any depth, with its decorators.

use tree_sitter::Node;

use super::{Candidate, each, text_of, unparenthesized};

pub(super) fn tests<'tree>(root: Node<'tree>, text: &str) -> Vec<Candidate<'tree>> {
    let mut found = Vec::new();
    each(root, &mut |node, ancestors| {
        if matches!(node.kind(), "function_definition" | "class_definition")
            && let Some(name) = node.child_by_field_name("name")
        {
            let decorated = ancestors
                .last()
                .copied()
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
    let expression = unparenthesized(expression);
    let name = unparenthesized(
        expression
            .child_by_field_name("function")
            .unwrap_or(expression),
    );
    if name.kind() == "identifier" {
        return text_of(name, text) == "skip";
    }
    let Some(owner) = receiver(name, text, "skip") else {
        return false;
    };
    matches!(text_of(owner, text), "unittest" | "mark")
        || receiver(owner, text, "mark").is_some_and(|module| text_of(module, text) == "pytest")
}

/// The receiver of an attribute access, ignoring grouping at each level.
fn receiver<'tree>(node: Node<'tree>, text: &str, attribute: &str) -> Option<Node<'tree>> {
    if node.kind() != "attribute"
        || text_of(node.child_by_field_name("attribute")?, text) != attribute
    {
        return None;
    }
    node.child_by_field_name("object").map(unparenthesized)
}
