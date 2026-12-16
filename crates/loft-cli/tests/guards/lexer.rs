//! The Rust lexing the guards share: where a comment, a string or a character literal that starts
//! at a place of a source runs to, so that a guard reads code, or comments, and not the other.

/// The length of the comment, string or character literal `rest` starts with; none for code.
pub(super) fn skipped(rest: &[char]) -> usize {
    match rest {
        ['/', '/', ..] => rest.iter().position(|&c| c == '\n').unwrap_or(rest.len()),
        ['/', '*', ..] => block_comment(rest),
        ['"', ..] => quoted(rest),
        ['r', '#' | '"', ..] => raw(rest),
        // The escaped character, which may itself be a quote, then the closing quote.
        ['\'', '\\', _, ..] => rest[3..]
            .iter()
            .position(|&c| c == '\'')
            .map_or(1, |end| end + 4),
        ['\'', _, '\'', ..] => 3,
        _ => 0,
    }
}

/// The length of the block comment, nested ones within it, that `rest` starts with.
fn block_comment(rest: &[char]) -> usize {
    let (mut at, mut depth) = (0, 0_usize);
    while at + 1 < rest.len() {
        match (rest[at], rest[at + 1]) {
            ('/', '*') => depth += 1,
            ('*', '/') => depth -= 1,
            _ => {
                at += 1;
                continue;
            }
        }
        at += 2;
        if depth == 0 {
            return at;
        }
    }
    rest.len()
}

/// The length of the string literal `rest` starts with, escapes within it.
fn quoted(rest: &[char]) -> usize {
    let mut at = 1;
    while at < rest.len() && rest[at] != '"' {
        at += if rest[at] == '\\' { 2 } else { 1 };
    }
    (at + 1).min(rest.len())
}

/// The length of the raw string literal `rest` starts with; none where `r` begins no raw string,
/// as in a raw identifier.
fn raw(rest: &[char]) -> usize {
    let hashes = rest[1..].iter().take_while(|&&c| c == '#').count();
    if rest.get(1 + hashes) != Some(&'"') {
        return 0;
    }
    let close: Vec<char> = std::iter::once('"')
        .chain(std::iter::repeat_n('#', hashes))
        .collect();
    rest[2 + hashes..]
        .windows(close.len())
        .position(|window| window == close.as_slice())
        .map_or(rest.len(), |end| 2 + hashes + end + close.len())
}

#[test]
fn an_escaped_character_literal_is_skipped_whole() {
    for (literal, length) in [
        ("'\\''", 4),
        ("'\\\\'", 4),
        ("'\\n'", 4),
        ("'\\u{1F}'", 8),
        ("'a'", 3),
    ] {
        let chars: Vec<char> = format!("{literal},'\"'").chars().collect();
        assert_eq!(skipped(&chars), length, "{literal}");
    }
}
