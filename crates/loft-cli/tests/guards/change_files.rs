//! Each change file under `changes/` describes one change for the readers of the release notes:
//! a kind in its front matter, a lead of one sentence, and at most a short paragraph after it,
//! with a migration note closing a breaking change. `scripts/changelog.sh` gathers the files into
//! a release's entry in `CHANGELOG.md`; this guard holds each file to those rules.

use std::fs;

use crate::common::workspace;

/// The kinds a change file may name, in the order a release's entry gives them.
const KINDS: [&str; 5] = ["breaking", "security", "added", "changed", "fixed"];

/// The longest lead, in characters.
const LEAD_CHARACTERS: usize = 160;

/// The longest paragraph after the lead, and the longest migration note, in words.
const PARAGRAPH_WORDS: usize = 80;

/// What opens a breaking change's migration note.
const MIGRATION: &str = "Migration:";

/// The kind the front matter of `text` names, if it has a front matter that names one, and the
/// paragraphs after it, each joined into one line.
fn parse(text: &str) -> (Option<&str>, Vec<String>) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, paragraphs(text));
    };
    let Some(end) = rest.find("\n---\n") else {
        return (None, paragraphs(text));
    };
    let kind = rest[..end]
        .lines()
        .find_map(|line| line.strip_prefix("kind:"))
        .map(str::trim);
    (kind, paragraphs(&rest[end + 5..]))
}

/// The paragraphs of `body`, each with its lines joined by a space.
fn paragraphs(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in body.lines().map(str::trim) {
        if line.is_empty() {
            if !current.is_empty() {
                found.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        found.push(current.join(" "));
    }
    found
}

/// How many sentences `text` holds: one, and one more for each end of a sentence followed by
/// another. A code span counts as a capital, since a sentence may open with one, and its own dots
/// end nothing.
fn sentences(text: &str) -> usize {
    let mut plain = String::new();
    for (index, part) in text.split('`').enumerate() {
        plain.push_str(if index % 2 == 1 { "C" } else { part });
    }
    let chars: Vec<char> = plain.chars().collect();
    let ends = chars
        .windows(3)
        .filter(|w| matches!(w[0], '.' | '?' | '!') && w[1] == ' ' && w[2].is_uppercase())
        .count();
    1 + ends
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Each rule the change file `name`, holding `text`, breaks, as a message that names the file.
fn problems(name: &str, text: &str) -> Vec<String> {
    let (kind, paragraphs) = parse(text);
    let mut found = Vec::new();
    match kind {
        None => found.push(format!("{name}: names no kind")),
        Some(kind) if !KINDS.contains(&kind) => found.push(format!(
            "{name}: its kind `{kind}` is none of {}",
            KINDS.join(", ")
        )),
        Some(_) => {}
    }
    let Some((lead, mut rest)) = paragraphs.split_first().map(|(l, r)| (l, r.to_vec())) else {
        found.push(format!("{name}: holds no lead"));
        return found;
    };
    if sentences(lead) > 1 {
        found.push(format!("{name}: its lead is more than one sentence"));
    }
    let length = lead.chars().count();
    if length > LEAD_CHARACTERS {
        found.push(format!(
            "{name}: its lead is {length} characters, more than {LEAD_CHARACTERS}"
        ));
    }
    if kind == Some("breaking") {
        match rest.pop() {
            Some(note) if note.starts_with(MIGRATION) => {
                if words(&note) > PARAGRAPH_WORDS {
                    found.push(format!(
                        "{name}: its migration note is {} words, more than {PARAGRAPH_WORDS}",
                        words(&note)
                    ));
                }
            }
            _ => found.push(format!(
                "{name}: a breaking change ends with no migration note opening `{MIGRATION}`"
            )),
        }
    }
    if rest.len() > 1 {
        found.push(format!(
            "{name}: holds {} paragraphs after its lead, more than one",
            rest.len()
        ));
    }
    for paragraph in &rest {
        if words(paragraph) > PARAGRAPH_WORDS {
            found.push(format!(
                "{name}: a paragraph is {} words, more than {PARAGRAPH_WORDS}",
                words(paragraph)
            ));
        }
    }
    found
}

#[test]
fn every_change_file_of_the_repository_keeps_the_rules() {
    let dir = workspace().join("changes");
    let mut found = Vec::new();
    let mut read = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name == "README.md"
            || path
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("md"))
        {
            continue;
        }
        read += 1;
        found.extend(problems(&name, &fs::read_to_string(&path).unwrap()));
    }
    assert!(
        found.is_empty(),
        "{read} change files read:\n{}",
        found.join("\n")
    );
}

/// What a change file that keeps every rule breaks.
const NONE: [String; 0] = [];

/// A change file of `kind` holding `body` after its front matter.
fn file(kind: &str, body: &str) -> String {
    format!("---\nkind: {kind}\n---\n{body}")
}

fn words_long(count: usize) -> String {
    vec!["word"; count].join(" ")
}

#[test]
fn a_change_file_without_a_front_matter_names_no_kind() {
    assert_eq!(problems("a.md", "A lead.\n"), ["a.md: names no kind"]);
}

#[test]
fn a_change_file_of_an_unknown_kind_is_named_with_its_kind() {
    assert_eq!(
        problems("a.md", &file("improved", "A lead.\n")),
        ["a.md: its kind `improved` is none of breaking, security, added, changed, fixed"]
    );
}

#[test]
fn a_change_file_of_each_kind_passes() {
    for kind in KINDS {
        let body = if kind == "breaking" {
            "A lead.\n\nMigration: do this.\n"
        } else {
            "A lead.\n"
        };
        assert_eq!(problems("a.md", &file(kind, body)), NONE, "{kind}");
    }
}

#[test]
fn a_lead_of_two_sentences_fails() {
    assert_eq!(
        problems("a.md", &file("added", "A lead. `loft` does more.\n")),
        ["a.md: its lead is more than one sentence"]
    );
}

#[test]
fn the_dots_of_a_version_or_a_code_span_end_no_sentence() {
    let lead = "The `loftspec::base.yaml` reader of 2.4.4 reads `a. B` again.\n";
    assert_eq!(problems("a.md", &file("fixed", lead)), NONE);
}

#[test]
fn a_lead_over_160_characters_fails_with_its_length() {
    let lead = format!("{}.\n", "a".repeat(160));
    assert_eq!(
        problems("a.md", &file("added", &lead)),
        ["a.md: its lead is 161 characters, more than 160"]
    );
}

#[test]
fn a_change_file_with_no_lead_fails() {
    assert_eq!(
        problems("a.md", &file("added", "\n")),
        ["a.md: holds no lead"]
    );
}

#[test]
fn a_lead_of_one_sentence_of_160_characters_passes() {
    let lead = format!("{}.\n", "a".repeat(159));
    assert_eq!(problems("a.md", &file("added", &lead)), NONE);
}

#[test]
fn a_lead_may_wrap_over_lines() {
    let lead = "A lead that\nwraps over\nthree lines.\n\nA paragraph.\n";
    assert_eq!(problems("a.md", &file("changed", lead)), NONE);
}

#[test]
fn two_paragraphs_after_the_lead_fail() {
    assert_eq!(
        problems("a.md", &file("changed", "A lead.\n\nOne.\n\nTwo.\n")),
        ["a.md: holds 2 paragraphs after its lead, more than one"]
    );
}

#[test]
fn a_paragraph_over_80_words_fails_with_its_count() {
    let body = format!("A lead.\n\n{}.\n", words_long(81));
    assert_eq!(
        problems("a.md", &file("changed", &body)),
        ["a.md: a paragraph is 81 words, more than 80"]
    );
    let body = format!("A lead.\n\n{}.\n", words_long(80));
    assert_eq!(problems("a.md", &file("changed", &body)), NONE);
}

#[test]
fn a_lead_alone_passes() {
    assert_eq!(problems("a.md", &file("fixed", "A lead.\n")), NONE);
}

#[test]
fn a_breaking_change_without_a_migration_note_fails() {
    assert_eq!(
        problems("a.md", &file("breaking", "A lead.\n\nA paragraph.\n")),
        ["a.md: a breaking change ends with no migration note opening `Migration:`"]
    );
}

#[test]
fn a_breaking_change_with_a_lead_a_paragraph_and_a_migration_note_passes() {
    let body = "A lead.\n\nA paragraph.\n\nMigration: rename it.\n";
    assert_eq!(problems("a.md", &file("breaking", body)), NONE);
}

#[test]
fn a_migration_note_over_80_words_fails() {
    let body = format!("A lead.\n\nMigration: {}.\n", words_long(80));
    assert_eq!(
        problems("a.md", &file("breaking", &body)),
        ["a.md: its migration note is 81 words, more than 80"]
    );
}
