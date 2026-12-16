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
use loftspec::base::text::code_spans;
use loftspec::codec;
use loftspec::identity::Label;
use loftspec::ids::ElementId;
use loftspec::model::decision::StateKind;
use loftspec::model::document::Document;
use loftspec::model::index::Index;

use super::lexer::skipped;
use crate::common::help::every_help;
use crate::common::{Scratch, crate_sources, document_at, reading_list, shown, workspace};

/// The labels of this document that `lines`, each with its number, cite outside code, in order,
/// as the number of the line each stands on, that line and the label. Code spans are read as the
/// Format reads them, over a paragraph: the lines up to a blank one or one that is `None`, as code
/// is between comments, so that a span may run on from one line into the next. A fenced block is
/// code to its closing fence, blank lines and all, or to the next `None`.
fn cited<'a>(
    lines: impl IntoIterator<Item = (usize, Option<&'a str>)>,
) -> Vec<(usize, &'a str, Label)> {
    let mut found = Vec::new();
    let mut paragraph: Vec<(usize, &str)> = Vec::new();
    let mut fence = None;
    for (number, line) in lines.into_iter().chain([(0, None)]) {
        let prose = match (line, fence) {
            (None, _) => {
                fence = None;
                None
            }
            (Some(line), Some(open)) => {
                fence = fence.filter(|_| !closes(line, open));
                None
            }
            (Some(line), None) => {
                fence = opens(line);
                Some(line).filter(|line| fence.is_none() && !line.trim().is_empty())
            }
        };
        match prose {
            Some(line) => paragraph.push((number, line)),
            None => found.extend(cited_in(&std::mem::take(&mut paragraph))),
        }
    }
    found
}

/// The fence `line` opens, as its character and length, as `CommonMark` reads one: a run of at
/// least three backticks or tildes, and for backticks an info string that holds none.
fn opens(line: &str) -> Option<(char, usize)> {
    let line = line.trim_start();
    let mark = line
        .chars()
        .next()
        .filter(|mark| matches!(mark, '`' | '~'))?;
    let length = line.chars().take_while(|&c| c == mark).count();
    let info = &line[length..];
    (length >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, length))
}

/// Whether `line` closes the fence `open`: a run of its character at least as long, and nothing
/// else.
fn closes(line: &str, (mark, length): (char, usize)) -> bool {
    let line = line.trim();
    line.chars().all(|c| c == mark) && line.chars().count() >= length
}

/// The labels one paragraph of numbered lines cites outside its code spans.
fn cited_in<'a>(paragraph: &[(usize, &'a str)]) -> Vec<(usize, &'a str, Label)> {
    let text = paragraph
        .iter()
        .map(|(_, line)| *line)
        .collect::<Vec<_>>()
        .join("\n");
    let mut prose = text.clone().into_bytes();
    for span in code_spans(&text) {
        prose[span].fill(b' ');
    }
    let prose = String::from_utf8_lossy(&prose);
    label_spans(&prose)
        .into_iter()
        .filter(|span| !span.qualified && span.handle.is_none())
        .map(|span| {
            let (number, line) = paragraph[text[..span.range.start].matches('\n').count()];
            (number, line, span.label)
        })
        .collect()
}

#[test]
fn no_help_cites_a_label_of_the_specification() {
    let helps = every_help();
    // Commands the help lists and the shared registry runs none of, so only the walk reaches them.
    for nested in [
        "loft remote login",
        "loft interface login",
        "loft yard read",
    ] {
        assert!(
            helps.iter().any(|(command, _)| command == nested),
            "the walk did not reach {nested}"
        );
    }
    let mut citations = Vec::new();
    for (command, text) in &helps {
        for (_, line, label) in cited((1..).zip(text.lines().map(Some))) {
            citations.push(format!("{command} --help: {label}: {}", line.trim()));
        }
    }
    assert_eq!(citations, Vec::<String>::new());
}

#[test]
fn the_walk_reads_the_help_of_a_hidden_command() {
    let helps = every_help();
    assert!(
        helps
            .iter()
            .any(|(command, text)| command.starts_with("loft skill package") && !text.is_empty()),
        "{:?}",
        helps.iter().map(|(command, _)| command).collect::<Vec<_>>()
    );
}

#[test]
fn a_label_is_cited_only_in_prose_outside_code_spans() {
    let lines = [
        Some("Read `spec/` (RQ-136)."),
        Some("An example: `RQ-12`, D-9/RQ-997 and other:RQ-996."),
        Some("A `wrapped"),
        Some("RQ-995` span, then RQ-994."),
        Some(""),
        Some("RQ-993 `opens"),
        None,
        Some("RQ-992 after code."),
        Some("It's `x, RQ-991 after a backtick nothing closes."),
        None,
        Some("``a`b RQ-990`` in a double span."),
        None,
        Some("```text"),
        Some("spec: RQ-989"),
        Some(""),
        Some("RQ-988 still in the fence"),
        Some("```"),
        Some("RQ-987 after the fence."),
        None,
        Some("~~~~"),
        Some("~~~ a shorter run closes nothing"),
        Some("~~~~"),
        Some("RQ-986 after a closed tilde fence."),
        None,
        Some("```loft check``` meets RQ-985, a span and no fence,"),
        Some("as RQ-984 shows."),
        None,
        Some("```text"),
        Some("RQ-983 in a fence that code ends"),
        None,
        Some("RQ-982 after it."),
    ];
    let found: Vec<(usize, String)> = cited((1..).zip(lines))
        .into_iter()
        .map(|(number, _, label)| (number, label.to_string()))
        .collect();
    let expected = [
        (1, "RQ-136"),
        (4, "RQ-994"),
        (6, "RQ-993"),
        (8, "RQ-992"),
        (9, "RQ-991"),
        (18, "RQ-987"),
        (23, "RQ-986"),
        (25, "RQ-985"),
        (26, "RQ-984"),
        (31, "RQ-982"),
    ]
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
    let kind = decision.state.kind();
    (kind.is_settled() || kind == StateKind::Rejected)
        .then_some("names a decision that no longer holds")
}

/// The comments of `text`, each line's text with its number: a line comment after its `//`,
/// `///` or `//!`, and each line of a block comment without its `/*`, `/**`, `/*!`, leading `*`
/// and `*/`. A line of code, or a blank one, is `None`, and so comes before a comment that follows
/// code on its line; a comment within a string is code.
fn comments(text: &str) -> Vec<(usize, Option<&str>)> {
    let starts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let chars: Vec<char> = text.chars().collect();
    let mut entries = Vec::new();
    let (mut at, mut line, mut entered) = (0, 1, false);
    while at < chars.len() {
        let length = skipped(&chars[at..]).max(1);
        let end = starts.get(at + length).copied().unwrap_or(text.len());
        let piece = &text[starts[at]..end];
        if piece.starts_with("//") || piece.starts_with("/*") {
            for (offset, part) in (0..).zip(piece.split('\n')) {
                entries.push((line + offset, Some(comment_text(part))));
            }
            entered = true;
        } else if piece == "\n" {
            if !entered {
                entries.push((line, None));
            }
            entered = false;
        } else if !piece.trim().is_empty() {
            if entries.last() != Some(&(line, None)) {
                entries.push((line, None));
            }
            entered = true;
        }
        line += piece.matches('\n').count();
        at += length;
    }
    entries
}

/// One line of a comment without its markers.
fn comment_text(part: &str) -> &str {
    let part = part.trim_start();
    let part = part.strip_suffix("*/").unwrap_or(part);
    let part = part
        .strip_prefix("//")
        .or_else(|| part.strip_prefix("/*"))
        .map_or_else(
            || part.strip_prefix('*').unwrap_or(part),
            |rest| rest.trim_start_matches(['/', '*']),
        );
    part.strip_prefix('!').unwrap_or(part)
}

/// Each citation of `text`'s comments that `document` refuses, as `file:line: label why`.
fn refused(file: &str, text: &str, document: &Document, index: &Index) -> Vec<String> {
    cited(comments(text))
        .into_iter()
        .filter_map(|(number, _, label)| {
            let why = refusal(label, document, index)?;
            Some(format!("{file}:{number}: {label} {why}"))
        })
        .collect()
}

#[test]
fn every_label_a_source_comment_cites_names_what_spec_holds() {
    let document = document_at(&workspace());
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
    // The Reading List holds ADR-1 accepted, ADR-2 superseded, ADR-4 rejected and ADR-5 retired.
    let mut document = codec::read(&reading_list()).unwrap();
    let removed = decision_at(&document, "ADR-3");
    document.decisions.remove(removed);
    let text = "/// Meets ADR-1.\n// See ADR-2.\nlet adr = \"RQ-999\"; // ADR-3 went.\n\
                //RQ-998 never was.\n// ADR-4 was rejected.\n//! ADR-5 was retired.\n\
                let raw = r\"\n// RQ-997 in a string\n\";\n\
                let a = 1; // takes `x\nlet b = 2; // RQ-996 never was `y\n\
                /// ~~~text\nfn f() {} // See RQ-995.\n\
                /** Meets ADR-2. */\n/*\n * RQ-994 in a block.\n */\n";
    let index = Index::build(&document).0;
    assert_eq!(
        refused("a.rs", text, &document, &index),
        [
            "a.rs:2: ADR-2 names a decision that no longer holds",
            "a.rs:3: ADR-3 names what spec/ no longer holds",
            "a.rs:4: RQ-998 names nothing spec/ binds",
            "a.rs:5: ADR-4 names a decision that no longer holds",
            "a.rs:6: ADR-5 names a decision that no longer holds",
            "a.rs:11: RQ-996 names nothing spec/ binds",
            "a.rs:13: RQ-995 names nothing spec/ binds",
            "a.rs:14: ADR-2 names a decision that no longer holds",
            "a.rs:16: RQ-994 names nothing spec/ binds",
        ]
    );
}

#[test]
fn reading_the_document_leaves_an_interrupted_save_as_it_is() {
    let scratch = Scratch::with_reading_list();
    let save = scratch.0.join(".loft/save");
    fs::create_dir_all(&save).unwrap();
    let document = document_at(&scratch.0);
    assert_ne!(document.decisions, []);
    assert!(save.is_dir());
}
