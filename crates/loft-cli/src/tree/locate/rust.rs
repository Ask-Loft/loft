//! A Rust test: a function, at any depth of modules, implementations and functions, with the
//! attributes written directly before it; and, inside a macro invocation such as `proptest!`,
//! the tokens from `fn` and its name through the next group in braces, with the qualifiers such as
//! `pub` and `async` and the attributes written directly before them, whatever comments lie among
//! them. A `fn` followed by `;` before any group in braces declares no test.

use tree_sitter::{Node, TreeCursor};

use super::{Candidate, each, text_of};

pub(super) fn tests<'tree>(root: Node<'tree>, text: &str) -> Vec<Candidate<'tree>> {
    let mut found = Vec::new();
    let mut cursor = root.walk();
    each(root, &mut |node, _| {
        if node.kind() == "token_tree" {
            found.extend(in_macro(node, text));
        } else {
            found.extend(functions(node, &mut cursor, text));
        }
    });
    found
}

/// The functions among the children of `node`, read with `cursor`, each from the first of the
/// attributes written directly before it. The children are read once, in order, carrying the
/// attributes met since the last child that is neither an attribute nor a comment: a sibling looked
/// up from the function would cost a walk down from the root for each attribute.
fn functions<'tree>(
    node: Node<'tree>,
    cursor: &mut TreeCursor<'tree>,
    text: &str,
) -> Vec<Candidate<'tree>> {
    let mut found = Vec::new();
    let mut attributes: Option<(Node<'tree>, bool)> = None;
    for child in node.children(cursor) {
        match child.kind() {
            "attribute_item" => attributes.get_or_insert((child, false)).1 |= ignores(child, text),
            kind if kind.ends_with("comment") => {}
            kind => {
                let (first, ignored) = attributes.take().unwrap_or((child, false));
                if kind == "function_item"
                    && let Some(name) = child.child_by_field_name("name")
                {
                    let name = text_of(name, text).to_owned();
                    let mut candidate = Candidate::between(name, first, child, node);
                    candidate.lines.on_demand = ignored;
                    found.push(candidate);
                }
            }
        }
    }
    found
}

/// Whether the attribute item `attribute` is `#[ignore]`, with a reason or without one.
fn ignores(attribute: Node<'_>, text: &str) -> bool {
    first_named(attribute)
        .and_then(first_named)
        .is_some_and(|path| matches!(text_of(path, text), "ignore" | "r#ignore"))
}

fn first_named(node: Node<'_>) -> Option<Node<'_>> {
    node.named_children(&mut node.walk())
        .find(|child| !child.kind().ends_with("comment"))
}

/// The functions written as tokens directly in the group `node` of a macro invocation; its
/// comments are passed over.
fn in_macro<'tree>(node: Node<'tree>, text: &str) -> Vec<Candidate<'tree>> {
    let mut cursor = node.walk();
    let tokens: Vec<Node<'_>> = node
        .children(&mut cursor)
        .filter(|token| !token.kind().ends_with("comment"))
        .collect();
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if text_of(*token, text) != "fn" {
            continue;
        }
        let Some(name) = tokens
            .get(at + 1)
            .filter(|name| name.kind() == "identifier")
        else {
            continue;
        };
        let Some(body) = body(&tokens[at + 2..], text) else {
            continue;
        };
        let qualified = qualifiers(&tokens[..at], text);
        let (attribute, ignored) = attributes(&tokens[..qualified], text);
        let first = attribute
            .or_else(|| tokens.get(qualified).copied())
            .unwrap_or(*token);
        let name = text_of(*name, text).to_owned();
        let mut candidate = Candidate::between(name, first, body, node);
        candidate.lines.on_demand = ignored;
        found.push(candidate);
    }
    found
}

/// The group in braces that ends the signature in `tokens`; none where a `;` comes first.
fn body<'tree>(tokens: &[Node<'tree>], text: &str) -> Option<Node<'tree>> {
    tokens
        .iter()
        .find(|token| {
            let written = text_of(**token, text);
            written == ";" || (token.kind() == "token_tree" && written.starts_with('{'))
        })
        .copied()
        .filter(|token| text_of(*token, text) != ";")
}

/// The words that may come between a function's attributes and its `fn`.
const QUALIFIERS: [&str; 5] = ["pub", "async", "unsafe", "const", "extern"];

/// The index in `tokens` where the qualifiers that end it begin: `pub` with an optional group in
/// parentheses, `async`, `unsafe`, `const`, and `extern` with an optional ABI string.
fn qualifiers(tokens: &[Node<'_>], text: &str) -> usize {
    let mut start = tokens.len();
    while start > 0 {
        let token = tokens[start - 1];
        let written = text_of(token, text);
        let before = start.checked_sub(2).map(|at| text_of(tokens[at], text));
        let step = if QUALIFIERS.contains(&written) {
            1
        } else if (token.kind() == "token_tree"
            && written.starts_with('(')
            && before == Some("pub"))
            || (token.kind() == "string_literal" && before == Some("extern"))
        {
            2
        } else {
            break;
        };
        start -= step;
    }
    start
}

/// The first token of the attributes, each `#` and a group in brackets, that end `tokens`.
fn attributes<'tree>(tokens: &[Node<'tree>], text: &str) -> (Option<Node<'tree>>, bool) {
    let mut ignored = false;
    let mut first = None;
    let mut end = tokens.len();
    while end >= 2 {
        let (hash, group) = (tokens[end - 2], tokens[end - 1]);
        if text_of(hash, text) != "#" || !text_of(group, text).starts_with('[') {
            break;
        }
        ignored |= first_named(group)
            .is_some_and(|name| matches!(text_of(name, text), "ignore" | "r#ignore"))
            && group
                .children(&mut group.walk())
                .filter(|n| !n.kind().ends_with("comment"))
                .nth(2)
                .is_some_and(|next| matches!(text_of(next, text), "]" | "="));
        first = Some(hash);
        end -= 2;
    }
    (first, ignored)
}
