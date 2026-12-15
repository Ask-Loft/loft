//! A shell command split into simple commands and words, as the Claude mod's `shell.ts` splits
//! it, and the `loft` subcommands it runs (the Feature "Record a session's events"): `loft` by
//! its name, by a path to it, or through a shell variable it sets to either; never a word of
//! quoted text or of a heredoc.

use std::collections::HashMap;

/// `loft`'s own subcommands: a name is taken only from this list.
const LOFT_SUBCOMMANDS: &[&str] = &[
    "init",
    "fmt",
    "check",
    "import",
    "publish",
    "pull",
    "find",
    "terms",
    "reconcile",
    "verify",
    "status",
    "review",
    "merge-driver",
    "skill",
    "record-install",
    "remote",
    "interface",
    "telemetry",
    "update-check",
    "yard",
    "render",
];

/// A word of a shell command, and whether any of it was quoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub quoted: bool,
}

/// The command with every heredoc's body left out.
fn without_heredocs(command: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut ending: Option<String> = None;
    for line in command.split('\n') {
        if let Some(end) = &ending {
            if line.trim() == end {
                ending = None;
            }
            continue;
        }
        kept.push(line);
        ending = heredoc_end(line);
    }
    kept.join("\n")
}

/// The word that ends the heredoc `line` opens, where it opens one: `<<END`, `<<-END`,
/// `<<'END'` or `<<"END"`, at the first `<<` that opens one, as `shell.ts`'s pattern finds it.
fn heredoc_end(line: &str) -> Option<String> {
    // `<<<` is a here-string, which opens no heredoc.
    line.match_indices("<<").find_map(|(at, _)| {
        let here_string = line[..at].ends_with('<') || line[at + 2..].starts_with('<');
        (!here_string)
            .then(|| heredoc_at(&line[at + 2..]))
            .flatten()
    })
}

/// The word that ends a heredoc whose `<<` `rest` follows, where it opens one.
fn heredoc_at(rest: &str) -> Option<String> {
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let rest = rest.trim_start_matches([' ', '\t']);
    let (quote, rest) = match rest.chars().next() {
        Some(quote @ ('\'' | '"')) => (Some(quote), &rest[1..]),
        _ => (None, rest),
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let starts = name.chars().next()?;
    if starts.is_ascii_digit() {
        return None;
    }
    if let Some(quote) = quote
        && !rest[name.len()..].starts_with(quote)
    {
        return None;
    }
    Some(name)
}

/// Whether `name` is a shell variable's name: a letter or `_`, then letters, digits and `_`.
pub fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The name of the variable that `word` is alone: `$NAME` or `${NAME}`.
pub fn variable_name(word: &str) -> Option<&str> {
    let body = word.strip_prefix('$')?;
    let name = match body.strip_prefix('{') {
        Some(braced) => braced.strip_suffix('}')?,
        None => body,
    };
    is_name(name).then_some(name)
}

/// The simple commands of a shell command, each as its words, with every heredoc's body left out.
/// A subshell's `(` and `)` are each a command of their own word, so that a reader can tell where
/// a subshell's `cd` ends; an `&` within a redirection, as in `2>&1` or `&>`, stays in its word.
pub fn commands_of(command: &str) -> Vec<Vec<Word>> {
    let source: Vec<char> = without_heredocs(command).chars().collect();
    let mut commands: Vec<Vec<Word>> = vec![Vec::new()];
    let mut word: Option<Word> = None;
    let mut i = 0;
    while i < source.len() {
        let c = source[i];
        if c == '\'' || c == '"' {
            let close = source[i + 1..]
                .iter()
                .position(|&d| d == c)
                .map_or(source.len(), |at| i + 1 + at);
            let inner: String = source[i + 1..close].iter().collect();
            let building = word.get_or_insert_with(|| Word {
                text: String::new(),
                quoted: false,
            });
            building.quoted |= !(c == '"' && variable_name(&inner).is_some());
            building.text.push_str(&inner);
            i = close;
        } else if c == ' ' || c == '\t' {
            commands.last_mut().unwrap().extend(word.take());
        } else if c == '&'
            && (word.as_ref().is_some_and(|w| w.text.ends_with(['<', '>']))
                || source.get(i + 1) == Some(&'>'))
        {
            word.get_or_insert_with(|| Word {
                text: String::new(),
                quoted: false,
            })
            .text
            .push(c);
        } else if c == '(' || c == ')' {
            commands.last_mut().unwrap().extend(word.take());
            if !commands.last().unwrap().is_empty() {
                commands.push(Vec::new());
            }
            commands.last_mut().unwrap().push(Word {
                text: c.to_string(),
                quoted: false,
            });
            commands.push(Vec::new());
        } else if matches!(c, ';' | '&' | '|' | '\n') {
            commands.last_mut().unwrap().extend(word.take());
            if !commands.last().unwrap().is_empty() {
                commands.push(Vec::new());
            }
        } else {
            word.get_or_insert_with(|| Word {
                text: String::new(),
                quoted: false,
            })
            .text
            .push(c);
        }
        i += 1;
    }
    commands.last_mut().unwrap().extend(word.take());
    commands.retain(|words| !words.is_empty());
    commands
}

/// The name and value of `word` where it assigns a shell variable: `NAME=value`.
pub fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    is_name(name).then_some((name, value))
}

/// The number of words that open `words` by assigning shell variables.
pub fn assignments(words: &[Word]) -> usize {
    words
        .iter()
        .take_while(|word| !word.quoted && assignment(&word.text).is_some())
        .count()
}

/// Whether `word` is `loft` or a path to it.
pub fn is_loft(word: &str) -> bool {
    word == "loft"
        || ["/loft", "\\loft", "/loft.exe", "\\loft.exe"]
            .iter()
            .any(|end| word.ends_with(end))
}

/// The words a simple command gives `loft`, where it runs `loft` by its name or a path to it:
/// those after the program and the assignments before it; none for any other command.
pub fn loft_args(words: &[Word]) -> Option<&[Word]> {
    let n = assignments(words);
    let first = words.get(n)?;
    (!first.quoted && is_loft(&first.text)).then(|| &words[n + 1..])
}

/// The programs the simple commands run, each named once, in the order they run: each one's
/// first word after any environment assignments, and none of the words after it. A command that
/// only assigns variables, and a subshell's `(` and `)`, run none.
pub fn programs(commands: &[Vec<Word>]) -> Vec<String> {
    let mut programs: Vec<String> = Vec::new();
    for words in commands {
        let Some(first) = words.get(assignments(words)) else {
            continue;
        };
        let subshell = !first.quoted && (first.text == "(" || first.text == ")");
        if !subshell && !first.text.is_empty() && !programs.contains(&first.text) {
            programs.push(first.text.clone());
        }
    }
    programs
}

/// The `loft` subcommands the simple commands run, each named once, in the order they run.
pub fn loft_names(commands: &[Vec<Word>]) -> Vec<String> {
    let mut variables: HashMap<String, String> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for words in commands {
        let n = assignments(words);
        if n == words.len() {
            let assigned = words.iter().filter_map(|word| assignment(&word.text));
            variables.extend(assigned.map(|(name, value)| (name.to_owned(), value.to_owned())));
            continue;
        }
        let first = &words[n];
        let program = match variable_name(&first.text) {
            Some(name) => variables.get(name).cloned(),
            None => (!first.quoted).then(|| first.text.clone()),
        };
        if !program.is_some_and(|program| is_loft(&program)) {
            continue;
        }
        let sub = words[n + 1..]
            .iter()
            .find(|word| !word.text.starts_with('-'));
        if let Some(sub) = sub
            && !sub.quoted
            && LOFT_SUBCOMMANDS.contains(&sub.text.as_str())
            && !names.contains(&sub.text)
        {
            names.push(sub.text.clone());
        }
    }
    names
}
