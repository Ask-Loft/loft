//! A JavaScript or TypeScript test: a call to `it`, `test`, `describe`, `context`, `specify` or
//! `bench`, directly or through a modifier such as `.only` or a call such as `.each(…)`, and in
//! parentheses or not, whose first argument is a string, or a template literal without a
//! substitution, that names it. Of calls nested in one another that carry one name, the outermost
//! is the test.

use std::cmp::Reverse;

use tree_sitter::Node;

use super::{Candidate, each, strings, text_of, unparenthesized};

/// The functions that register a test or a group of tests.
const REGISTERS: [&str; 6] = ["it", "test", "describe", "context", "specify", "bench"];

/// The properties through which a registering function still registers.
const MODIFIERS: [&str; 6] = ["only", "skip", "todo", "concurrent", "sequential", "fails"];

/// The properties that are called first and return a registering function.
const CALLED: [&str; 3] = ["each", "skipIf", "runIf"];

pub(super) fn tests<'tree>(root: Node<'tree>, text: &str) -> Vec<Candidate<'tree>> {
    let mut found = Vec::new();
    each(root, &mut |node, ancestors| {
        if node.kind() == "call_expression"
            && let Some(candidate) = registered(node, ancestors, text)
        {
            found.push(candidate);
        }
    });
    outermost(found)
}

/// The registration and any unconditional skip along its modifier chain; `ancestors` are the
/// nodes above it, the nearest last.
fn registered<'tree>(
    node: Node<'tree>,
    ancestors: &[Node<'tree>],
    text: &str,
) -> Option<Candidate<'tree>> {
    let on_demand = registration(node.child_by_field_name("function")?, text)?;
    let arguments = node.child_by_field_name("arguments")?;
    let name = strings::value(strings::first_argument(arguments)?, text)?;
    let mut candidate = Candidate::spanning(name, node);
    candidate.lines.on_demand =
        on_demand || skipped_or_unfinished(node, ancestors, arguments, text);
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
/// `ancestors` are the nodes above `node`, the nearest last. Each parenthesis or assertion is
/// climbed only from the one expression it wraps, so the climbs of a file take time linear in it.
fn called_again<'tree>(mut node: Node<'tree>, ancestors: &[Node<'tree>]) -> bool {
    for &parent in ancestors.iter().rev() {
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
fn skipped_or_unfinished<'tree>(
    call: Node<'tree>,
    ancestors: &[Node<'tree>],
    arguments: Node<'_>,
    text: &str,
) -> bool {
    let mut cursor = arguments.walk();
    let mut args = arguments
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .skip(1)
        .map(option_expression);
    let options = match args.next() {
        None => return !called_again(call, ancestors),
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
/// name are compared, and tests that share one span lie within none of each other.
///
/// In the order of their names, then of where they start, the longer first, the tests of one name
/// kept so far end ever later, so a test lies within one read before it exactly when it lies
/// within the last one kept. One pass compares each test once, where comparing every two tests of
/// one name would cost the square of their number. The order is the caller's to restore.
fn outermost(mut found: Vec<Candidate<'_>>) -> Vec<Candidate<'_>> {
    found.sort_by(|a, b| {
        (a.name.as_str(), a.start, Reverse(a.end)).cmp(&(b.name.as_str(), b.start, Reverse(b.end)))
    });
    let mut kept: Vec<Candidate<'_>> = Vec::with_capacity(found.len());
    for candidate in found {
        let within = kept.last().is_some_and(|outer| {
            outer.name == candidate.name
                && candidate.end <= outer.end
                && (outer.start, outer.end) != (candidate.start, candidate.end)
        });
        if !within {
            kept.push(candidate);
        }
    }
    kept
}
