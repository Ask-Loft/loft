//! What the Format reads in prose (F-14, F-21): label references (RQ-53) and Markdown
//! heading lines in a body (RQ-54, RQ-100).

use loftspec::base::content::prose::{heading_lines, label_references};
use loftspec::identity::Label;

fn labels(text: &str) -> Vec<String> {
    label_references(text)
        .into_iter()
        .map(|label: Label| label.to_string())
        .collect()
}

#[test]
fn every_label_form_is_recognized() {
    assert_eq!(
        labels("P-1, FG-2, F-3, RQ-4, AC-5, CMP-6, CON-7, QA-8 and ADR-9."),
        [
            "P-1", "FG-2", "F-3", "RQ-4", "AC-5", "CMP-6", "CON-7", "QA-8", "ADR-9"
        ]
    );
}

#[test]
fn a_reference_with_a_document_prefix_is_recognized() {
    assert_eq!(
        labels("As D-2/RQ-12 and D-7/AC-3 state."),
        ["RQ-12", "AC-3"]
    );
}

#[test]
fn a_reference_in_backticks_or_brackets_is_recognized() {
    assert_eq!(
        labels("See `RQ-12` (AC-3) [ADR-4]."),
        ["RQ-12", "AC-3", "ADR-4"]
    );
}

#[test]
fn a_label_inside_a_longer_word_or_number_is_not_a_reference() {
    assert_eq!(
        labels("XRQ-1 RQ-1a RQ-12b BIG-RQ-3 RQ-01 FT-3 rq-4 RQ-"),
        Vec::<String>::new()
    );
    assert_eq!(labels("F-1.5 is a version, not F-1"), ["F-1"]);
}

#[test]
fn an_atx_heading_line_is_found_with_its_line_number() {
    assert_eq!(heading_lines("Intro.\n# Title\ntext\n### Deep"), [2, 4]);
    assert_eq!(heading_lines("   ## Indented three"), [1]);
}

#[test]
fn vertical_tab_and_form_feed_are_text_in_heading_markers() {
    for control in ['\x0b', '\x0c'] {
        for body in [
            format!("#{control}Title"),
            format!("Title\n--- {control}"),
            format!("Title\n==={control}"),
        ] {
            assert!(heading_lines(&body).is_empty(), "{body:?}");
        }
        let body = format!("> ##{control}First\n> Last\n> ---");
        assert_eq!(heading_lines(&body), [2], "{body:?}");
    }
}

#[test]
fn a_setext_heading_is_found_at_its_text_line() {
    assert_eq!(heading_lines("Title\n=====\n\nSub\n---\nmore"), [1, 4]);
}

#[test]
fn text_that_only_resembles_a_heading_is_not_one() {
    assert_eq!(
        heading_lines("#hashtag\n    # indented code\n\n---\n| a | b |\n|---|---|"),
        Vec::<usize>::new()
    );
    assert_eq!(
        heading_lines("```\n# in a fence\n```\n~~~\n## also\n~~~"),
        Vec::<usize>::new()
    );
    assert_eq!(heading_lines(""), Vec::<usize>::new());
}

#[test]
fn a_fence_hides_headings_until_a_valid_closer() {
    for inside in ["```", "~~~~", "````text", "```` \u{a0}", "    ````"] {
        let body = format!("   ````md\n{inside}\n# Hidden\n   `````  \n# Visible");
        assert_eq!(heading_lines(&body), [5], "{inside:?}");
    }
}

#[test]
fn list_fences_of_different_lengths_leave_the_following_heading_visible() {
    let body = "- ````md\n  a\n  ````\n- ```sh\n  b\n  ```\n\n# Real";
    assert_eq!(heading_lines(body), [8]);
}

#[test]
fn a_list_fence_hides_shell_comments_until_the_block_or_item_ends() {
    for body in [
        "- ```sh\r\n  # comment\r\n  ```\r\n# Real\r\n",
        "- ```sh\n  # comment\n  echo hi\n# Real",
        // A lone carriage return puts two fence delimiters on one body line.
        "~~~\nx\n~~~\r- ~~~\n# Real",
    ] {
        assert_eq!(heading_lines(body), [4], "{body:?}");
    }
}

#[test]
fn a_quoted_fence_is_not_paragraph_text_for_a_setext_underline() {
    assert_eq!(heading_lines("> ~~~\n> # comment\n> ~~~\n---\n# Real"), [5]);
}

#[test]
fn headings_before_and_between_fenced_blocks_remain_visible() {
    let body = "# Café\n```\n# Hidden\n```\n# Visible\n~~~\n# Hidden\n~~~";
    assert_eq!(heading_lines(body), [1, 5]);
}

#[test]
fn an_unclosed_tilde_fence_allows_backticks_in_its_info_string() {
    assert_eq!(
        heading_lines("~~~~ a `span`\n# Hidden\n~~~\nAlso hidden\n==="),
        Vec::<usize>::new()
    );
}

#[test]
fn a_backtick_in_the_info_string_leaves_the_line_as_paragraph_text() {
    assert_eq!(heading_lines("```code```\n---\n# Visible"), [1, 3]);
}

#[test]
fn a_setext_underline_after_a_fence_cannot_turn_the_closer_into_a_heading() {
    assert_eq!(
        heading_lines("~~~\nHidden\n---\n~~~\n---\nVisible\n==="),
        [6]
    );
}

fn spans(text: &str) -> Vec<(&str, String, bool)> {
    loftspec::base::content::prose::label_spans(text)
        .into_iter()
        .map(|span| {
            (
                &text[span.range.clone()],
                span.label.to_string(),
                span.qualified,
            )
        })
        .collect()
}

#[test]
fn a_label_span_covers_the_label_alone_and_says_whether_a_document_qualifies_it() {
    let text = "See RQ-5 and D-2/AC-7, not XRQ-6.";
    assert_eq!(
        spans(text),
        [
            ("RQ-5", "RQ-5".to_owned(), false),
            ("AC-7", "AC-7".to_owned(), true)
        ]
    );
}

#[test]
fn label_spans_find_the_references_label_references_finds() {
    for text in ["RQ-1, F-2 and ADR-3.", "RQ-1.5 RQ-2_ D-7/F-9 (CMP-4)", ""] {
        let from_spans: Vec<_> = loftspec::base::content::prose::label_spans(text)
            .into_iter()
            .map(|span| span.label)
            .collect();
        assert_eq!(from_spans, label_references(text), "{text}");
    }
}
