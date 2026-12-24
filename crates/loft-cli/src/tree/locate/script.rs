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
    candidate.lines.on_demand = on_demand;
    Some(candidate)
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
