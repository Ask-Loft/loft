//! A JavaScript or TypeScript test: a call to `it`, `test`, `describe`, `context`, `specify` or
//! `bench`, directly or through a modifier such as `.only` or a call such as `.each(…)`, and in
//! parentheses or not, whose first argument is a string, or a template literal without a
//! substitution, that names it. Of calls nested in one another that carry one name, the outermost
//! is the test.

use std::cmp::Reverse;
use std::collections::HashSet;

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
    // The calls whose result the call around them calls in turn, as a curried registration such
    // as `test("name")(fn)` is called, each marked from that call: the walk reaches a call before
    // the calls within it, where a climb from each call to the one around it would cost a walk
    // down from the root for each parenthesis or assertion between them.
    let mut called_again = HashSet::new();
    each(root, &mut |node, _| {
        if node.kind() != "call_expression" {
            return;
        }
        if let Some(function) = node.child_by_field_name("function")
            && let callee = unwrapped(function)
            && callee.kind() == "call_expression"
        {
            called_again.insert(callee.id());
        }
        let again = called_again.remove(&node.id());
        if let Some(candidate) = registered(node, text, again) {
            found.push(candidate);
        }
    });
    outermost(found)
}

/// The registration and any unconditional skip along its modifier chain; `called_again` where
/// the call around it calls its result.
fn registered<'tree>(
    node: Node<'tree>,
    text: &str,
    called_again: bool,
) -> Option<Candidate<'tree>> {
    let on_demand = registration(node.child_by_field_name("function")?, text)?;
    let arguments = node.child_by_field_name("arguments")?;
    let name = strings::value(strings::first_argument(arguments)?, text)?;
    let mut candidate = Candidate::spanning(name, node);
    candidate.lines.on_demand = on_demand || skipped_or_unfinished(called_again, arguments, text);
    Some(candidate)
}

/// `node` without the parentheses and TypeScript assertions around it, which leave its value
/// unchanged.
fn unwrapped(mut node: Node<'_>) -> Node<'_> {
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

/// A name alone marks an unfinished test, unless the call is `called_again`: a curried
/// registration such as `test("name")(fn)` supplies the body in the next call. Otherwise read
/// only literal options, since a spread or a computed key can override either flag.
fn skipped_or_unfinished(called_again: bool, arguments: Node<'_>, text: &str) -> bool {
    let mut cursor = arguments.walk();
    let mut args = arguments
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .skip(1)
        .map(unwrapped);
    let options = match args.next() {
        None => return !called_again,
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
            .map(unwrapped)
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
        "computed_property_name" => strings::value(unwrapped(strings::first_argument(key)?), text),
        _ => strings::value(key, text),
    }
}

/// None for an unrelated call, otherwise whether its registration skips the test.
fn registration(callee: Node<'_>, text: &str) -> Option<bool> {
    let callee = unparenthesized(callee);
    let (member, allowed) = match callee.kind() {
        "identifier" => return REGISTERS.contains(&text_of(callee, text)).then_some(false),
        "member_expression" => (callee, MODIFIERS.as_slice()),
        "call_expression" => (callee.child_by_field_name("function")?, CALLED.as_slice()),
        _ => return None,
    };
    let name = text_of(member.child_by_field_name("property")?, text);
    if member.kind() != "member_expression" || !allowed.contains(&name) {
        return None;
    }
    let skipped = registration(member.child_by_field_name("object")?, text)?;
    Some(skipped || matches!(name, "skip" | "todo"))
}

/// `found` without each test that lies within another test of the same name; only tests of one
/// name are compared.
///
/// Read in the order of their names, then of where they start, the longer first, a test lies
/// within another exactly when a test of its name read earlier, with another span, ends no sooner.
/// One pass in that order therefore compares each test with the furthest end read before it, where
/// comparing every two tests of one name would cost the square of their number.
fn outermost(found: Vec<Candidate<'_>>) -> Vec<Candidate<'_>> {
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by_key(|&at| {
        let candidate = &found[at];
        (
            candidate.name.as_str(),
            candidate.start,
            Reverse(candidate.end),
        )
    });
    let mut kept = vec![true; found.len()];
    // The span read last, and the furthest end of the spans of its name read before it; tests
    // that share one span are read together and lie within none of each other.
    let mut last: Option<(&str, usize, usize)> = None;
    let mut reach: Option<usize> = None;
    for at in order {
        let candidate = &found[at];
        let span = (candidate.name.as_str(), candidate.start, candidate.end);
        if last != Some(span) {
            reach = match last {
                Some((name, _, end)) if name == span.0 => Some(reach.map_or(end, |r| r.max(end))),
                _ => None,
            };
            last = Some(span);
        }
        kept[at] = reach.is_none_or(|reach| reach < candidate.end);
    }
    found
        .into_iter()
        .zip(kept)
        .filter_map(|(candidate, kept)| kept.then_some(candidate))
        .collect()
}
