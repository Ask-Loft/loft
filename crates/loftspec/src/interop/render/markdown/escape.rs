//! Text written into Markdown: a code span fenced past any backticks inside, and a name
//! written inline with Markdown's markers escaped.

/// A code span whose fence is one backtick longer than the longest run inside.
pub(super) fn code_span(value: &str) -> String {
    let longest = value.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    format!("{fence}{value}{fence}")
}

/// A name written inline: backslashes and Markdown markers escaped, line breaks as spaces.
pub(super) fn escape_inline(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut copied = 0;
    for span in crate::base::text::code_spans(value) {
        out.push_str(&escape_prose(&value[copied..span.start]));
        out.push_str(&escape_code(&value[span.clone()]));
        copied = span.end;
    }
    out.push_str(&escape_prose(&value[copied..]));
    out
}

/// Text outside code spans: every character Markdown would read as markup.
fn escape_prose(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(['\n', '\r'], " ")
        .replace('|', "\\|")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace('#', "\\#")
}

/// A code span, which Markdown shows as written: only a line break and `|`, which would end a
/// table cell, change.
fn escape_code(value: &str) -> String {
    value.replace(['\n', '\r'], " ").replace('|', "\\|")
}
