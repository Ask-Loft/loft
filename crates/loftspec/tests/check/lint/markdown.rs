//! `V2-009` (F-21): a Markdown construct in a body outside the Format's subset of paragraphs,
//! lists, code spans, fenced code blocks, emphasis and links; and a body that holds one is read
//! and linted, not refused.

use loftspec::codec::Files;
use loftspec::ids::SectionId;
use loftspec::inspect::check::{Checked, check};
use loftspec::inspect::lint::{RuleId, Severity};
use loftspec::model::document::Document;
use loftspec::model::tree::Section;

use crate::common::check::lint::{findings, keys, of, severity};
use crate::common::text::with_feature_body;
use crate::common::{NESTED_FENCES, key, small_document};

/// The small document with the Feature's body set to `body`.
fn with_body(body: &str) -> Document {
    let mut document = small_document();
    document.products[0].feature_groups[0].features[0]
        .details
        .body = Some(body.to_owned());
    document
}

/// The body lines of the `V2-009` findings of `document`, in report order.
fn lines(document: &Document) -> Vec<Option<usize>> {
    of(&findings(document), RuleId::V2009)
        .iter()
        .map(|finding| finding.body_line)
        .collect()
}

#[test]
fn each_construct_outside_the_subset_is_one_v2_009_naming_the_node_and_its_first_line() {
    let mut document = with_body("Intro.\n\n> Quoted\n> on two lines.\n\n> ~~Old~~ text.\n");
    document.products[0].feature_groups[0].features[0]
        .details
        .sections
        .push(Section {
            id: Some(SectionId::new(key(70))),
            name: "Notes".to_owned(),
            body: "Text.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n".to_owned(),
            sections: Vec::new(),
            ext: loftspec::base::content::ext::Ext::new(),
        });
    let all = findings(&document);
    let found: Vec<_> = of(&all, RuleId::V2009)
        .into_iter()
        .map(|finding| (keys(finding), finding.body_line))
        .collect();
    // The second block quote holds struck-through text: nested constructs each count.
    assert_eq!(
        found,
        [
            (vec![key(3)], Some(3)),
            (vec![key(3)], Some(6)),
            (vec![key(3)], Some(6)),
            (vec![key(70)], Some(3)),
        ]
    );
}

#[test]
fn raw_html_as_a_block_or_inline_is_v2_009() {
    let block = "Intro.\n\n<div>\nA block.\n</div>\n";
    assert_eq!(lines(&with_body(block)), [Some(3)]);
    let inline = "Intro.\n\nA <br> break.\n";
    assert_eq!(lines(&with_body(inline)), [Some(3)]);
}

#[test]
fn each_listed_construct_is_outside_the_subset() {
    for (construct, body) in [
        ("a block quote", "Text.\n\n> Quoted."),
        ("a table", "Text.\n\n| a | b |\n|---|---|\n| 1 | 2 |"),
        ("an image", "Text.\n\nSee ![a chart](chart.png)."),
        ("a thematic break", "Text.\n\n***\n\nMore."),
        ("an indented code block", "Text.\n\n    let x = 1;"),
        ("a footnote", "Text.\n\n[^1]: A note."),
        ("a task list item", "Text.\n\n- [ ] Write it."),
        ("struck-through text", "Text.\n\nIt is ~~old~~ new."),
    ] {
        assert_eq!(lines(&with_body(body)), [Some(3)], "{construct}");
    }
}

#[test]
fn a_break_after_a_nonparagraph_block_does_not_make_a_heading() {
    for body in [
        "- item\n---",
        "1. item\n---",
        "> quote\n---",
        "***\n---",
        "---\n---",
        "| x | y |\n|---|---|\n| a | b |\n---",
        "[id]: /url\n---",
        "[id]: /url\n===",
        "[id]: /url\n---\n[id]: /url\n---",
        "\tcode\n---",
    ] {
        let all = findings(&with_body(body));
        assert!(of(&all, RuleId::V2001).is_empty(), "{body:?}");
    }
}

#[test]
fn headings_at_any_depth_name_the_marker_or_last_text_line() {
    for (body, line) in [
        ("- # Item", 1),
        ("> ## Quote", 1),
        ("- Item\n  ---", 1),
        ("> - First\n>   Last\n>   ===", 2),
        ("[^a]: # Note\n\nSee [^a].", 1),
        ("[^a]: # Note", 1),
        ("x | y\n---", 1),
        ("[a]: /url\n===\nText\n---", 3),
        ("First  \nLast\n---\n", 2),
        ("Café\r\n\r\n> Title\r\n> ---\r\n", 3),
        ("Intro\n#", 2),
        ("#\x0cText\n#\x0bText\n# Heading", 3),
    ] {
        let all = findings(&with_body(body));
        let found = of(&all, RuleId::V2001);
        assert_eq!(found.len(), 1, "{body:?}");
        assert_eq!(keys(found[0]), [key(3)], "{body:?}");
        assert_eq!(found[0].body_line, Some(line), "{body:?}");
    }
}

#[test]
fn indented_code_ends_at_a_lone_carriage_return_before_more_markdown() {
    let all = findings(&with_body("\tcode\r\rTitle\n---\n    code\r***"));
    let headings = of(&all, RuleId::V2001);
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0].body_line, Some(1));
    let constructs: Vec<_> = of(&all, RuleId::V2009)
        .iter()
        .map(|finding| finding.body_line)
        .collect();
    assert_eq!(constructs, [Some(1), Some(3), Some(3)]);
}

#[test]
fn headings_separated_by_a_lone_carriage_return_share_a_body_line() {
    let all = findings(&with_body("Intro\r# One\r# Two\nNext\nLast\r---\n# Final"));
    let lines: Vec<_> = of(&all, RuleId::V2001)
        .iter()
        .map(|finding| finding.body_line)
        .collect();
    assert_eq!(lines, [Some(1), Some(3), Some(4)]);
}

#[test]
fn hash_lines_in_html_blocks_are_not_headings() {
    for body in [
        "<details>\n<summary>Setup</summary>\n```sh\n# install\nnpm ci\n```\n</details>",
        "<!--\n~~~\n# Example\n~~~\n-->",
        "<div>\n# Not a heading\n</div>",
    ] {
        let document = with_body(body);
        assert_eq!(lines(&document), [Some(1)], "{body}");
        assert_eq!(of(&findings(&document), RuleId::V2001).len(), 0, "{body}");
    }
}

#[test]
fn a_heading_after_the_blank_line_ending_an_html_block_is_reported() {
    let document = with_body("<div>\n# Hidden\n</div>\n\n# Real");
    let all = findings(&document);
    let headings = of(&all, RuleId::V2001);
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0].body_line, Some(5));
}

#[test]
fn mixed_case_html_end_tags_leave_later_headings_and_breaks_visible() {
    for tag in ["PRE", "sTyLe", "Script", "textAREA"] {
        let open = tag.to_ascii_lowercase();
        let body = format!("<{open}>\n# Hidden\n</{tag}>\n# Real\n***");
        let all = findings(&with_body(&body));
        let locations = |rule| {
            of(&all, rule)
                .into_iter()
                .map(|finding| (keys(finding), finding.body_line))
                .collect::<Vec<_>>()
        };
        assert_eq!(locations(RuleId::V2001), [(vec![key(3)], Some(4))], "{tag}");
        assert_eq!(
            locations(RuleId::V2009),
            [(vec![key(3)], Some(1)), (vec![key(3)], Some(5))],
            "{tag}"
        );
    }
}

#[test]
fn headings_after_a_fence_closed_with_a_tab_are_reported() {
    let document = with_body("~~~\ncode\n~~~\t\n\n# Real\n\nMore\n===");
    let all = findings(&document);
    let headings: Vec<_> = of(&all, RuleId::V2001)
        .into_iter()
        .map(|finding| finding.body_line)
        .collect();
    assert_eq!(headings, [Some(5), Some(7)]);
}

#[test]
fn a_tab_after_a_list_fence_keeps_later_findings_on_their_lines() {
    let body = "- ```sh\r\n  # hidden\r\n  ``` \t\t \r\n  # Real\r\n  > Quoted\r\n";
    let all = findings(&with_body(body));
    for (rule, line) in [(RuleId::V2001, 4), (RuleId::V2009, 5)] {
        let found = of(&all, rule);
        assert_eq!(found.len(), 1, "{rule:?}");
        assert_eq!(keys(found[0]), [key(3)]);
        assert_eq!(found[0].body_line, Some(line));
    }
}

#[test]
fn a_tab_after_a_closing_fence_does_not_hide_a_thematic_break() {
    let document = with_body("~~~\n***\n~~~\t\n***");
    assert_eq!(lines(&document), [Some(4)]);
}

#[test]
fn only_the_heading_after_nested_fences_is_reported() {
    let all = findings(&with_body(NESTED_FENCES));
    let headings: Vec<_> = of(&all, RuleId::V2001)
        .into_iter()
        .map(|finding| (keys(finding), finding.body_line))
        .collect();
    assert_eq!(headings, [(vec![key(3)], Some(11))]);
}

#[test]
fn a_heading_is_not_v2_009() {
    let document = with_body("Intro.\n\n## Detail\n\nText.\nUnderlined\n----------\n");
    assert_eq!(of(&findings(&document), RuleId::V2001).len(), 2);
    assert_eq!(lines(&document), []);
}

#[test]
fn text_inside_a_fenced_code_block_or_a_code_span_is_not_v2_009() {
    let body = "Intro.\n\n```\n<div>\n> quoted\n| a | b |\n|---|---|\n    indented\n***\n```\n\n\
                The `<br>`, `~~old~~` and `![a](b.png)` spans.\n";
    assert_eq!(lines(&with_body(body)), []);
}

#[test]
fn a_body_written_only_in_the_subset_is_not_v2_009() {
    let body = "A paragraph with *emphasis*, **strong** text, a `code span`, a\n\
                [link](https://example.com) and <https://example.com>.  \n\
                A hard break came before this line.\n\n\
                - A bullet\n  - nested\n- Another\n\n\
                1. First\n2. Second\n\n\
                ```rust\nlet x = 1;\n```\n";
    assert_eq!(lines(&with_body(body)), []);
    assert_eq!(lines(&small_document()), []);
}

#[test]
fn v2_009_is_info_by_default() {
    assert_eq!(severity(RuleId::V2009), Severity::Info);
}

/// The rules of the findings a tree checks with, after asserting it read and validated.
fn checked_rules(files: &Files) -> Vec<RuleId> {
    match check(files) {
        Checked::Read {
            invalid,
            config,
            findings,
        } => {
            assert!(invalid.is_empty() && config.is_empty(), "{invalid:?}");
            findings.iter().map(|finding| finding.rule).collect()
        }
        Checked::Unread(errors) => panic!("refused: {errors:?}"),
    }
}

#[test]
fn raw_html_in_a_body_is_a_lint_finding_not_a_read_error() {
    let files = with_feature_body("Keys <b>address</b> nodes.\n\n<div>\nA block.\n</div>");
    let rules = checked_rules(&files);
    assert_eq!(
        rules.iter().filter(|rule| **rule == RuleId::V2009).count(),
        3
    );
}

#[test]
fn any_other_construct_in_a_body_is_a_lint_finding_not_a_read_error() {
    let files =
        with_feature_body("Keys address nodes.\n\n> Quoted.\n\n| a | b |\n|---|---|\n| 1 | 2 |");
    let rules = checked_rules(&files);
    assert_eq!(
        rules.iter().filter(|rule| **rule == RuleId::V2009).count(),
        2
    );
}
