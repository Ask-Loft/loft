//! What the Format reads in prose: the label references a name or body makes (RQ-53,
//! RQ-102) and the Markdown heading lines in a body (RQ-54, RQ-100).

use std::borrow::Cow;
use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

use crate::identity::Label;
use crate::slug::Slug;

/// The label references in `text`, in order: `P-n`, `FG-n`, `F-n`, `RQ-n`, `AC-n`, `CMP-n`,
/// `CON-n`, `QA-n` and `ADR-n`, each optionally after a document prefix `D-n/` (AC-188,
/// AC-189). A reference stands on its own: it neither continues a word, a number or another
/// label, nor runs into a letter, a digit or a decimal point followed by a digit.
#[must_use]
pub fn label_references(text: &str) -> Vec<Label> {
    label_spans(text)
        .into_iter()
        .map(|span| span.label)
        .collect()
}

/// A label reference in a text: where the label stands, the label, whether a document prefix
/// `D-n/` qualifies it, and the handle of another document it is cited under, as
/// `<handle>:<label>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelSpan {
    /// The bytes of the label itself, without its document prefix or its handle.
    pub range: Range<usize>,
    pub label: Label,
    pub qualified: bool,
    /// The handle a citation of another document's label names, as `<handle>:<label>`.
    pub handle: Option<String>,
}

/// The label references in `text`, in order, as [`label_references`] finds them, each with
/// where it stands.
#[must_use]
pub fn label_spans(text: &str) -> Vec<LabelSpan> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let starts_word = position == 0 || !continues_word(bytes[position - 1]);
        if starts_word && bytes[position].is_ascii_uppercase() {
            let start = after_document_prefix(bytes, position);
            if let Some((label, end)) = label_at(text, start) {
                let qualified = start != position;
                spans.push(LabelSpan {
                    range: start..end,
                    label,
                    qualified,
                    handle: (!qualified)
                        .then(|| handle_before(text, position))
                        .flatten(),
                });
                position = end;
                continue;
            }
        }
        position += 1;
    }
    spans
}

/// The handle that `<handle>:` names right before `position`: a slug, by the slug grammar, that
/// stands on its own.
fn handle_before(text: &str, position: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let colon = position.checked_sub(1).filter(|at| bytes[*at] == b':')?;
    let start = (0..colon)
        .rev()
        .take_while(|at| matches!(bytes[*at], b'a'..=b'z' | b'0'..=b'9' | b'-'))
        .last()?;
    let stands = start == 0 || !continues_word(bytes[start - 1]);
    let handle = Slug::parse(&text[start..colon]).ok()?;
    stands.then(|| handle.as_str().to_owned())
}

/// A byte that a reference cannot follow: letters, digits, `_`, `-` and `/`.
const fn continues_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'/')
}

/// The position after `D-n/` when `position` starts one, `position` otherwise.
fn after_document_prefix(bytes: &[u8], position: usize) -> usize {
    let rest = &bytes[position..];
    let Some(digits) = rest.strip_prefix(b"D-") else {
        return position;
    };
    let count = digits
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if count > 0 && digits.get(count) == Some(&b'/') {
        position + 2 + count + 1
    } else {
        position
    }
}

/// The label that starts at `start` and the position after it, if it stands on its own.
fn label_at(text: &str, start: usize) -> Option<(Label, usize)> {
    let bytes = text.as_bytes();
    let letters = bytes[start..]
        .iter()
        .take_while(|byte| byte.is_ascii_uppercase())
        .count();
    let hyphen = start + letters;
    if letters == 0 || bytes.get(hyphen) != Some(&b'-') {
        return None;
    }
    let digits = bytes[hyphen + 1..]
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let end = hyphen + 1 + digits;
    let runs_on = match bytes.get(end) {
        Some(byte) if byte.is_ascii_alphanumeric() || *byte == b'_' => true,
        Some(b'.') => bytes.get(end + 1).is_some_and(u8::is_ascii_digit),
        _ => false,
    };
    if digits == 0 || runs_on {
        return None;
    }
    Label::parse(&text[start..end])
        .ok()
        .map(|label| (label, end))
}

/// The 1-based numbers of the lines that open a Markdown heading in `body`, outside fenced code
/// and HTML blocks. An ATX heading starts with up to three spaces, one to six `#`, then a space,
/// a tab or the end of the line. A setext heading starts on the line underlined by `=` or `-`.
#[must_use]
pub fn heading_lines(body: &str) -> Vec<usize> {
    let mut headings = Vec::new();
    let masked = masked_lines(body);
    let mut previous_is_text = false;
    for (index, line) in body.lines().enumerate() {
        if masked.get(index) == Some(&true) {
            previous_is_text = false;
            continue;
        }
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if indent < 4 && is_atx_heading(trimmed) {
            headings.push(index + 1);
            previous_is_text = false;
            continue;
        }
        if previous_is_text && indent < 4 && is_setext_underline(trimmed) {
            headings.push(index);
            previous_is_text = false;
            continue;
        }
        previous_is_text = !line.trim().is_empty() && indent < 4;
    }
    headings
}

/// Heading detection and subset linting read `CommonMark` with GitHub tables, footnotes,
/// strikethrough and task lists. Leave math and superscript off so that `$` and `^` in
/// ordinary prose stay text.
pub(crate) fn body_markdown(body: &str, mut visit: impl FnMut(Event<'_>, Range<usize>)) {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;
    let input = parser_input(body);
    for (event, range) in Parser::new_ext(&input, options).into_offset_iter() {
        visit(event, range);
    }
}

/// The parser matches raw HTML openers case-insensitively but looks for literal
/// lowercase end tags. Keep all byte offsets intact for both callers.
fn parser_input(body: &str) -> Cow<'_, str> {
    let mut input = normalize_fence_tabs(body);
    for (start, _) in body.match_indices("</") {
        for tag in ["</pre>", "</style>", "</script>", "</textarea>"] {
            let range = start..start + tag.len();
            if let Some(text) = body.get(range.clone())
                && text != tag
                && text.eq_ignore_ascii_case(tag)
            {
                input.to_mut()[range].make_ascii_lowercase();
                break;
            }
        }
    }
    input
}

/// The parser accepts only spaces after a closing fence. Replace each trailing tab
/// with one space so the parser's byte offsets still refer to the original body.
fn normalize_fence_tabs(body: &str) -> Cow<'_, str> {
    let mut input = Cow::Borrowed(body);
    if !body.contains('\t') {
        return input;
    }
    let mut offset = 0;
    for line in body.split_inclusive(['\r', '\n']) {
        let trimmed = line.trim_end_matches([' ', '\t', '\r', '\n']);
        if trimmed.ends_with("```") || trimmed.ends_with("~~~") {
            for (index, _) in line[trimmed.len()..].match_indices('\t') {
                let at = offset + trimmed.len() + index;
                input.to_mut().replace_range(at..=at, " ");
            }
        }
        offset += line.len();
    }
    input
}

/// Mark the lines overlapping a fenced code or HTML block, including its delimiters.
/// Lines beyond the last block need no entries.
fn masked_lines(body: &str) -> Vec<bool> {
    let mut mask = Vec::new();
    if !body.contains("```") && !body.contains("~~~") && !body.contains('<') {
        return mask;
    }
    let mut lines = body.split_inclusive('\n');
    let mut end = 0;
    body_markdown(body, |event, range| {
        let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)) | Tag::HtmlBlock) = event else {
            return;
        };
        while end < range.end
            && let Some(line) = lines.next()
        {
            end += line.len();
            mask.push(end > range.start);
        }
    });
    mask
}

fn is_atx_heading(line: &str) -> bool {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    (1..=6).contains(&hashes) && matches!(line.as_bytes().get(hashes), None | Some(b' ' | b'\t'))
}

fn is_setext_underline(line: &str) -> bool {
    let line = line.trim_end();
    !line.is_empty()
        && (line.bytes().all(|byte| byte == b'=') || line.bytes().all(|byte| byte == b'-'))
}
