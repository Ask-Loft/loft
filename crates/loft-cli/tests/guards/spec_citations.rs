//! What the sources cite of this repository's specification. `loft --help` cites none of it: a
//! label of `spec/` read in a person's own repository names one of their nodes, not the
//! Requirement a command meets. Labels are found by the Format's own scanner of prose, but
//! outside code spans, which may run on from one line into the next: the `RQ-12` a help text
//! gives as an example is no citation, nor is another document's label.

use loftspec::base::content::prose::label_spans;
use loftspec::identity::Label;

use crate::common::help::{commands_in, help};

/// The labels of this document that each line cites outside code spans, in order, as its
/// number, the line and the label. A code span may run on from one line into the next; a line
/// that is `None`, as code is between comments, or that holds nothing but its comment marker, as
/// between paragraphs, ends any span still open.
fn cited<'a>(lines: impl IntoIterator<Item = Option<&'a str>>) -> Vec<(usize, &'a str, Label)> {
    let mut inside = false;
    let mut found = Vec::new();
    for (number, line) in (1..).zip(lines) {
        let Some(line) = line.filter(|line| !line.trim().trim_matches(['/', '!']).is_empty())
        else {
            inside = false;
            continue;
        };
        let segments: Vec<&str> = line.split('`').collect();
        let prose = segments.iter().skip(usize::from(inside)).step_by(2);
        found.extend(
            prose
                .flat_map(|segment| label_spans(segment))
                .filter(|span| !span.qualified && span.handle.is_none())
                .map(|span| (number, line, span.label)),
        );
        inside ^= segments.len().is_multiple_of(2);
    }
    found
}

/// The help text of `loft` and of every command beneath it that a help lists, by its command.
fn every_help() -> Vec<(String, String)> {
    let mut pending = vec![Vec::<String>::new()];
    let mut helps = Vec::new();
    while let Some(command) = pending.pop() {
        let text = help(&command);
        for name in commands_in(&text) {
            pending.push(command.iter().cloned().chain([name]).collect());
        }
        let shown = std::iter::once("loft").chain(command.iter().map(String::as_str));
        helps.push((shown.collect::<Vec<_>>().join(" "), text));
    }
    helps
}

#[test]
fn no_help_cites_a_label_of_the_specification() {
    let helps = every_help();
    assert!(helps.len() > 40, "the walk found {} helps", helps.len());
    let mut citations = Vec::new();
    for (command, text) in &helps {
        for (_, line, label) in cited(text.lines().map(Some)) {
            citations.push(format!("{command} --help: {label}: {}", line.trim()));
        }
    }
    assert_eq!(citations, Vec::<String>::new());
}

#[test]
fn a_label_is_cited_only_in_prose_outside_code_spans() {
    let lines = [
        Some("Read `spec/` (RQ-136)."),
        Some("An example: `RQ-12`, D-9/RQ-997 and other:RQ-996."),
        Some("A `wrapped"),
        Some("RQ-995` span, then RQ-994."),
        Some("///"),
        Some("RQ-993 `opens"),
        None,
        Some("RQ-992 after code."),
    ];
    let found: Vec<(usize, String)> = cited(lines)
        .into_iter()
        .map(|(number, _, label)| (number, label.to_string()))
        .collect();
    let expected = [(1, "RQ-136"), (4, "RQ-994"), (6, "RQ-993"), (8, "RQ-992")]
        .map(|(number, label)| (number, label.to_owned()));
    assert_eq!(found, expected);
}
