//! What the sources cite of this repository's specification. `loft --help` cites none of it: a
//! label of `spec/` read in a person's own repository names one of their nodes, not the
//! Requirement a command meets. A comment of a crate's `src/` cites only a label that names a
//! node or decision the tree holds, and no decision that no longer holds: nothing else checks a
//! comment's citation. Labels are found by the Format's own scanner of prose, but outside code
//! spans, which may run on from one line into the next: the `RQ-12` a help text gives as an
//! example is no citation, nor is another document's label. Tests' comments are left out, since
//! they cite the labels of their fixtures.

use std::fs;

use loftspec::base::content::prose::label_spans;
use loftspec::codec;
use loftspec::identity::Label;
use loftspec::ids::ElementId;
use loftspec::model::decision::{DecisionState, StateKind};
use loftspec::model::document::Document;
use loftspec::model::index::Index;
use loftspec_store::{DocumentStore, FileStore};

use crate::common::help::{commands_in, help};
use crate::common::{crate_sources, reading_list, shown, workspace};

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

/// Why a comment may not cite `label`, or nothing where it may: the tree as it stands, not as
/// last published, decides, so a change that removes what a comment cites fails with it.
fn refusal(label: Label, document: &Document, index: &Index) -> Option<&'static str> {
    let Some(element) = document.bindings.resolve(label) else {
        return Some("names nothing spec/ binds");
    };
    if !index.holds(element) {
        return Some("names what spec/ no longer holds");
    }
    let ElementId::Decision(id) = element else {
        return None;
    };
    let decision = document
        .decisions
        .iter()
        .find(|decision| decision.id == id)?;
    matches!(
        decision.state.kind(),
        StateKind::Rejected | StateKind::Superseded | StateKind::Retired
    )
    .then_some("names a decision that no longer holds")
}

/// Each citation of `text`'s comments that `document` refuses, as `file:line: label why`.
fn refused(file: &str, text: &str, document: &Document, index: &Index) -> Vec<String> {
    let comments = text
        .lines()
        .map(|line| line.trim_start().starts_with("//").then_some(line));
    cited(comments)
        .into_iter()
        .filter_map(|(number, _, label)| {
            let why = refusal(label, document, index)?;
            Some(format!("{file}:{number}: {label} {why}"))
        })
        .collect()
}

#[test]
fn every_label_a_source_comment_cites_names_what_spec_holds() {
    let document = FileStore::open(&workspace()).unwrap().load().unwrap();
    let index = Index::build(&document).0;
    let files = crate_sources(&["src"]);
    assert!(files.len() > 300, "the scan found {} files", files.len());
    let refusals: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).unwrap();
            refused(&shown(file), &text, &document, &index)
        })
        .collect();
    assert_eq!(refusals, Vec::<String>::new());
}

/// Where `label` sits among `document`'s decisions.
fn decision_at(document: &Document, label: &str) -> usize {
    let Some(ElementId::Decision(id)) = document.bindings.resolve(label.parse().unwrap()) else {
        panic!("{label} names no decision");
    };
    document
        .decisions
        .iter()
        .position(|decision| decision.id == id)
        .unwrap()
}

#[test]
fn a_comment_citing_what_the_tree_no_longer_holds_is_refused() {
    let mut document = codec::read(&reading_list()).unwrap();
    let rejected = decision_at(&document, "ADR-2");
    document.decisions[rejected].state = DecisionState::Rejected {
        rationale: "Dropped.".to_owned(),
    };
    let removed = decision_at(&document, "ADR-3");
    document.decisions.remove(removed);
    let text = "/// Meets ADR-1.\n// See ADR-2.\nlet adr = \"RQ-999\";\n    // ADR-3 went.\n\
                // RQ-999 never was.\n//! `RQ-998`, D-9/RQ-997 and other:RQ-996\n\
                /// A `wrapped\n/// RQ-995` span, then RQ-994.\n///\n/// RQ-993 `opens\n\
                let a = 1;\n// RQ-992 ends it.\n";
    let index = Index::build(&document).0;
    assert_eq!(
        refused("a.rs", text, &document, &index),
        [
            "a.rs:2: ADR-2 names a decision that no longer holds",
            "a.rs:4: ADR-3 names what spec/ no longer holds",
            "a.rs:5: RQ-999 names nothing spec/ binds",
            "a.rs:8: RQ-994 names nothing spec/ binds",
            "a.rs:10: RQ-993 names nothing spec/ binds",
            "a.rs:12: RQ-992 names nothing spec/ binds",
        ]
    );
}
