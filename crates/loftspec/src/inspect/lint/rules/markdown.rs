//! Headings (`V2-001`) and constructs outside the Format's Markdown subset (`V2-009`). The subset
//! is paragraphs, bullet and numbered lists, code spans, fenced code blocks, emphasis (strong
//! included) and links, with the line breaks between them.

use pulldown_cmark::{CodeBlockKind, Event, Tag};

use crate::base::content::prose::body_markdown;
use crate::identity::Key;
use crate::inspect::lint::{Raw, RuleId};

/// Report the headings of `body` and its constructs outside the subset, each on its body line.
/// A construct inside another counts on its own. The parser leaves text inside fenced code
/// blocks and code spans as code.
pub(super) fn check(body: &str, key: Key, out: &mut Vec<Raw>) {
    let headings = body_markdown(body, |event, line| {
        if let Some(what) = construct(&event) {
            out.push(
                Raw::new(
                    RuleId::V2009,
                    vec![key],
                    format!("The body holds {what}, outside the Markdown subset."),
                )
                .line(Some(line)),
            );
        }
    });
    for line in headings {
        out.push(
            Raw::new(
                RuleId::V2001,
                vec![key],
                "The body holds a heading; use a Section.",
            )
            .line(Some(line)),
        );
    }
}

/// What an event starts, where it starts a construct outside the subset.
fn construct(event: &Event<'_>) -> Option<&'static str> {
    Some(match event {
        Event::Start(tag) => match tag {
            Tag::HtmlBlock => "an HTML block",
            Tag::BlockQuote(_) => "a block quote",
            Tag::CodeBlock(CodeBlockKind::Indented) => "an indented code block",
            Tag::FootnoteDefinition(_) => "a footnote",
            Tag::Table(_) => "a table",
            Tag::Strikethrough => "struck-through text",
            Tag::Image { .. } => "an image",
            _ => return None,
        },
        Event::InlineHtml(_) => "inline HTML",
        Event::FootnoteReference(_) => "a footnote reference",
        Event::Rule => "a thematic break",
        Event::TaskListMarker(_) => "a task list item",
        _ => return None,
    })
}
