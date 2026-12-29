//! A JavaScript or TypeScript test: a call to `it`, `test`, `describe`, `context`, `specify` or
//! `bench`, directly or through a modifier such as `.only` or a call such as `.each(…)`, and in
//! parentheses or not, whose first argument is a string, or a template literal without a
//! substitution, that names it. Of calls nested in one another that carry one name, the outermost
//! is the test.

use std::collections::HashMap;

use tree_sitter::Node;

use super::{Candidate, each, strings, text_of, unparenthesized};

/// The functions that register a test or a group of tests.
const REGISTERS: [&str; 6] = ["it", "test", "describe", "context", "specify", "bench"];

/// The properties through which a registering function still registers.
const MODIFIERS: [&str; 6] = ["only", "skip", "todo", "concurrent", "sequential", "fails"];

/// The properties that are called first and return a registering function.
const CALLED: [&str; 3] = ["each", "skipIf", "runIf"];

pub(super) fn tests(root: Node<'_>, text: &str) -> Vec<Candidate> {
    let mut found = Vec::new();
    each(root, &mut |node| {
        if node.kind() == "call_expression"
            && let Some(candidate) = registered(node, text)
        {
            found.push(candidate);
        }
    });
    outermost(found)
}

/// The registration and any unconditional skip along its modifier chain.
fn registered(node: Node<'_>, text: &str) -> Option<Candidate> {
    let on_demand = registration(node.child_by_field_name("function")?, text)?;
    let arguments = node.child_by_field_name("arguments")?;
    let name = strings::value(strings::first_argument(arguments)?, text)?;
    let mut candidate = Candidate::spanning(name, node);
    candidate.lines.on_demand = on_demand || skipped_or_unfinished(node, arguments, text);
    Some(candidate)
}

/// Parentheses and TypeScript assertions leave the value of an option unchanged.
fn option_expression(mut node: Node<'_>) -> Node<'_> {
    loop {
        node = unparenthesized(node);
        let mut cursor = node.walk();
        let mut parts = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() != "comment");
        let inner = match node.kind() {
            "as_expression" | "satisfies_expression" | "non_null_expression" => parts.next(),
            "type_assertion" => parts.nth(1),
            _ => return node,
        };
        let Some(inner) = inner else { return node };
        node = inner;
    }
}

/// A curried registration such as `test("name")(fn)` can supply the body in the next call.
fn called_again(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "call_expression" => return parent.child_by_field_name("function") == Some(node),
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion" => node = parent,
            _ => break,
        }
    }
    false
}

/// A name alone marks an unfinished test. Otherwise read only literal options, since a
/// spread or a computed key can override either flag.
fn skipped_or_unfinished(call: Node<'_>, arguments: Node<'_>, text: &str) -> bool {
    let mut cursor = arguments.walk();
    let mut args = arguments
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .skip(1)
        .map(option_expression);
    let options = match args.next() {
        None => return !called_again(call),
        Some(second) if second.kind() == "object" => second,
        Some(second) if second.kind() != "spread_element" => {
            let Some(last) = args.next().filter(|arg| arg.kind() == "object") else {
                return false;
            };
            if args.next().is_some() {
                return false;
            }
            last
        }
        Some(_) => return false,
    };
    let (mut skip, mut todo) = (false, false);
    for field in options.named_children(&mut options.walk()) {
        if field.kind() == "comment" {
            continue;
        }
        let Some(key) = option_key(field, text) else {
            (skip, todo) = (false, false);
            continue;
        };
        let flag = match key.as_str() {
            "skip" => &mut skip,
            "todo" => &mut todo,
            _ => continue,
        };
        *flag = field
            .child_by_field_name("value")
            .map(option_expression)
            .is_some_and(|value| {
                value.kind() == "true"
                    || strings::value(value, text).is_some_and(|reason| !reason.is_empty())
            });
    }
    skip || todo
}

fn option_key(field: Node<'_>, text: &str) -> Option<String> {
    let key = field
        .child_by_field_name("key")
        .or_else(|| field.child_by_field_name("name"))
        .unwrap_or(field);
    match key.kind() {
        "number" | "property_identifier" | "shorthand_property_identifier" => {
            Some(strings::script(text_of(key, text)))
        }
        "computed_property_name" => {
            strings::value(option_expression(strings::first_argument(key)?), text)
        }
        _ => strings::value(key, text),
    }
}

/// None for an unrelated call, otherwise whether its registration skips the test. The modifier
/// chain is followed in a loop, one link at a time, so a chain however long takes no more of the
/// thread's stack than a plain call.
fn registration(mut callee: Node<'_>, text: &str) -> Option<bool> {
    let mut skipped = false;
    loop {
        callee = unparenthesized(callee);
        let (member, allowed) = match callee.kind() {
            "identifier" => {
                return REGISTERS
                    .contains(&text_of(callee, text))
                    .then_some(skipped);
            }
            "member_expression" => (callee, MODIFIERS.as_slice()),
            "call_expression" => (callee.child_by_field_name("function")?, CALLED.as_slice()),
            _ => return None,
        };
        let name = text_of(member.child_by_field_name("property")?, text);
        if member.kind() != "member_expression" || !allowed.contains(&name) {
            return None;
        }
        skipped |= matches!(name, "skip" | "todo");
        callee = member.child_by_field_name("object")?;
    }
}

/// `found` without each test that lies within another test of the same name; only tests of one
/// name are compared.
fn outermost(found: Vec<Candidate>) -> Vec<Candidate> {
    let mut by_name: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for candidate in &found {
        let spans = by_name.entry(candidate.name.as_str()).or_default();
        spans.push((candidate.start, candidate.end));
    }
    let kept: Vec<bool> = found
        .iter()
        .map(|candidate| {
            let span = (candidate.start, candidate.end);
            !by_name[candidate.name.as_str()]
                .iter()
                .any(|&(start, end)| start <= span.0 && span.1 <= end && (start, end) != span)
        })
        .collect();
    found
        .into_iter()
        .zip(kept)
        .filter_map(|(candidate, kept)| kept.then_some(candidate))
        .collect()
}
