//! Every test file is a module of its crate's one test binary. Each crate declares its
//! integration tests as one binary, `tests/main.rs`, so Cargo no longer finds a file of `tests/`
//! by itself: a file that no module file declares would never be compiled or run. A guard fails
//! on such a file, at any depth of `tests/`.

use std::collections::BTreeMap;
use std::fs;

use crate::common::{shown, sources, workspace};

/// Whether `text`, a module file, declares the module `name`: a `mod name;` the compiler reads
/// at the file's top level, not one in a string, a comment or an inline module.
fn declares(text: &str, name: &str) -> bool {
    let top = top_level(text);
    let words: Vec<&str> = top
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ';'))
        .filter(|word| !word.is_empty())
        .collect();
    let declaration = format!("{name};");
    words
        .windows(2)
        .any(|pair| pair[0] == "mod" && pair[1] == declaration)
}

/// `text` with its strings, comments and whatever braces enclose blanked out, leaving what the
/// compiler reads at the top level of the module.
fn top_level(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut top = String::with_capacity(text.len());
    let (mut at, mut depth) = (0, 0_usize);
    while at < chars.len() {
        let skipped = skipped(&chars[at..]);
        if skipped > 0 {
            top.push(' ');
            at += skipped;
            continue;
        }
        let kept = match chars[at] {
            '{' => {
                depth += 1;
                ' '
            }
            '}' => {
                depth = depth.saturating_sub(1);
                ' '
            }
            c if depth == 0 => c,
            _ => ' ',
        };
        top.push(kept);
        at += 1;
    }
    top
}

/// The length of the comment, string or character literal `rest` starts with; none for code.
fn skipped(rest: &[char]) -> usize {
    match rest {
        ['/', '/', ..] => rest.iter().position(|&c| c == '\n').unwrap_or(rest.len()),
        ['/', '*', ..] => block_comment(rest),
        ['"', ..] => quoted(rest),
        ['r', '#' | '"', ..] => raw(rest),
        ['\'', '\\', ..] => rest[2..]
            .iter()
            .position(|&c| c == '\'')
            .map_or(1, |end| end + 3),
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

/// Whether the module file of the directory above `file` declares it: `main.rs` for a file
/// directly in `tests/`, else the directory's `mod.rs`.
fn declared(files: &BTreeMap<String, String>, file: &str) -> bool {
    let (dir, stem) = file.rsplit_once('/').unwrap_or(("", file));
    let stem = stem.strip_suffix(".rs").unwrap_or(stem);
    let (dir, name) = if stem == "mod" {
        dir.rsplit_once('/').unwrap_or(("", dir))
    } else {
        (dir, stem)
    };
    let parent = if dir.is_empty() {
        "main.rs".to_owned()
    } else {
        format!("{dir}/mod.rs")
    };
    files.get(&parent).is_some_and(|text| declares(text, name))
}

/// The files of one `tests/`, by their path from it, that no module file declares.
fn undeclared(files: &BTreeMap<String, String>) -> Vec<String> {
    files
        .keys()
        .filter(|file| file.as_str() != "main.rs" && !declared(files, file))
        .cloned()
        .collect()
}

#[test]
fn every_test_file_is_declared_in_its_crate_s_test_binary() {
    let mut missing = Vec::new();
    let mut crates = 0;
    for entry in fs::read_dir(workspace().join("crates")).unwrap() {
        let tests = entry.unwrap().path().join("tests");
        if !tests.is_dir() {
            continue;
        }
        crates += 1;
        let files: BTreeMap<String, String> = sources(&tests)
            .into_iter()
            .map(|path| {
                let file = path.strip_prefix(&tests).unwrap().display().to_string();
                (file.replace('\\', "/"), fs::read_to_string(&path).unwrap())
            })
            .collect();
        let shown = shown(&tests);
        missing.extend(
            undeclared(&files)
                .into_iter()
                .map(|file| format!("{shown}/{file}")),
        );
    }
    assert_eq!(crates, 10, "the scan found {crates} crates with tests");
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "declare each test file as `mod <file>;` in its directory's `mod.rs`, or in `main.rs` at \
         the top of `tests/`"
    );
}

#[test]
fn a_test_file_no_module_file_declares_is_reported_at_any_depth() {
    let tree: BTreeMap<String, String> = [
        ("main.rs", "mod check;\n#[cfg(unix)]\nmod yard;\n"),
        ("check.rs", ""),
        ("fmt.rs", ""),
        ("yard/mod.rs", "//! Yard.\n\npub mod codex;\nmod page;\n"),
        ("yard/codex/mod.rs", "pub(super) mod guards;\n"),
        ("yard/codex/guards.rs", ""),
        ("yard/codex/usage.rs", ""),
        ("yard/page.rs", ""),
        ("yard/serve.rs", ""),
    ]
    .into_iter()
    .map(|(file, text)| (file.to_owned(), text.to_owned()))
    .collect();
    assert_eq!(
        undeclared(&tree),
        ["fmt.rs", "yard/codex/usage.rs", "yard/serve.rs"]
    );
}

#[test]
fn a_declaration_in_a_string_a_comment_or_an_inline_module_declares_nothing() {
    let tree: BTreeMap<String, String> = [
        (
            "main.rs",
            "mod tree;\nconst FIXTURE: &str = r#\"\nmod fixture;\n\"#;\n/* mod commented; */\n\
             // mod lined;\nmod inline {\n    mod nested;\n}\nconst QUOTE: char = '\"';\n\
             const TEXT: &str = \"mod quoted;\";\n",
        ),
        ("tree.rs", ""),
        ("fixture.rs", ""),
        ("commented.rs", ""),
        ("lined.rs", ""),
        ("nested.rs", ""),
        ("quoted.rs", ""),
    ]
    .into_iter()
    .map(|(file, text)| (file.to_owned(), text.to_owned()))
    .collect();
    assert_eq!(
        undeclared(&tree),
        [
            "commented.rs",
            "fixture.rs",
            "lined.rs",
            "nested.rs",
            "quoted.rs"
        ]
    );
}
