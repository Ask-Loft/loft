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
    /// Whether single quotes keep the shell from putting in what a `$` of it names.
    pub literal: bool,
    /// Byte offset of the first unquoted output operator, even next to an argument.
    output: Option<usize>,
    expands: bool,
}

impl Word {
    pub(super) fn output(&self) -> Option<(&str, &str)> {
        let (before, op) = self.text.split_at(self.output?);
        Some((before, op.strip_prefix(">>").unwrap_or(&op[1..])))
    }

    pub(super) fn expands(&self) -> bool {
        self.expands
    }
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

/// What joins a simple command to the one after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    /// Nothing: the command's end, or a subshell's `(` or `)`.
    None,
    /// `&&`
    And,
    /// `||`
    Or,
    /// `|` or `|&`
    Pipe,
    /// `;` or a new line
    Next,
    /// `&`
    Background,
}

impl Joint {
    /// The operator that opens `source`, with its length.
    fn opening(source: &[char]) -> (Self, usize) {
        match source {
            ['&', '&', ..] => (Self::And, 2),
            ['|', '|', ..] => (Self::Or, 2),
            ['|', '&', ..] => (Self::Pipe, 2),
            ['|', ..] => (Self::Pipe, 1),
            ['&', ..] => (Self::Background, 1),
            _ => (Self::Next, 1),
        }
    }
}

/// A simple command of a shell command, with what joins it to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub words: Vec<Word>,
    pub joint: Joint,
}

impl Piece {
    /// Whether it is the subshell's parenthesis `text`.
    pub fn is(&self, text: &str) -> bool {
        matches!(&self.words[..], [word] if !word.quoted && word.text == text)
    }
}

/// The pieces read so far, the words of the one being read, and its word being read.
#[derive(Default)]
struct Reading {
    pieces: Vec<Piece>,
    words: Vec<Word>,
    word: Option<Word>,
}

impl Reading {
    /// The word being read, begun where none is.
    fn word(&mut self) -> &mut Word {
        self.word.get_or_insert_with(|| Word {
            text: String::new(),
            quoted: false,
            literal: false,
            output: None,
            expands: false,
        })
    }

    fn end_word(&mut self) {
        self.words.extend(self.word.take());
    }

    /// Ends the piece being read at `joint`; with none being read, joins the last piece, as a
    /// subshell's `)`, where nothing joined it yet.
    fn end_piece(&mut self, joint: Joint) {
        self.end_word();
        if !self.words.is_empty() {
            let words = std::mem::take(&mut self.words);
            self.pieces.push(Piece { words, joint });
        } else if let Some(last) = self.pieces.last_mut()
            && last.joint == Joint::None
        {
            last.joint = joint;
        }
    }
}

/// The simple commands of a shell command, each with what joins it to the next. Every heredoc's
/// body and every comment is left out, and a line that ends in `\` goes on in the next. A
/// subshell's `(` and `)` are each a piece of their own word, so that a reader can tell where a
/// subshell's `cd` ends; an `&` within a redirection, as in `2>&1` or `&>`, stays in its word.
pub fn pieces_of(command: &str) -> Vec<Piece> {
    let source: Vec<char> = without_heredocs(command).chars().collect();
    let mut reading = Reading::default();
    // In a shell condition or arithmetic expression, '>' compares values.
    let mut comparison_end = None;
    let mut i = 0;
    while i < source.len() {
        let c = source[i];
        let next = source.get(i + 1).copied();
        let mut read = 1;
        if next == Some(c) {
            match c {
                '(' if comparison_end.is_none() => comparison_end = Some(')'),
                '[' if comparison_end.is_none() => comparison_end = Some(']'),
                end if comparison_end == Some(end) => comparison_end = None,
                _ => {}
            }
        }
        match c {
            '\'' | '"' => {
                let close = closing_quote(&source, i);
                let inner: String = source[i + 1..close].iter().collect();
                let word = reading.word();
                word.quoted |= !(c == '"' && variable_name(&inner).is_some());
                word.literal |= c == '\'' && inner.contains('$');
                word.expands |= c == '"' && inner.contains(['$', '`']);
                word.text.push_str(&inner);
                read = close + 1 - i;
            }
            '\\' if next == Some('\n') => read = 2,
            '\\' if next.is_some_and(|next| ESCAPED.contains(next)) => {
                reading.word().text.extend(next);
                read = 2;
            }
            '#' if reading.word.is_none() => {
                let line = source[i..].iter().position(|&c| c == '\n');
                read = line.unwrap_or(source.len() - i);
            }
            ' ' | '\t' => reading.end_word(),
            '&' if next == Some('>')
                || (reading.word.as_ref()).is_some_and(|w| w.text.ends_with(['<', '>'])) =>
            {
                reading.word().text.push(c);
            }
            '(' | ')' => {
                reading.end_piece(Joint::None);
                reading.word().text.push(c);
                reading.end_piece(Joint::None);
            }
            ';' | '&' | '|' | '\n' => {
                let (joint, length) = Joint::opening(&source[i..]);
                reading.end_piece(joint);
                read = length;
            }
            _ => {
                let word = reading.word();
                if c == '>' && comparison_end.is_none() && !word.text.ends_with('\\') {
                    word.output.get_or_insert(word.text.len());
                    // Only expansion of the operand makes its destination unknown.
                    word.expands = false;
                }
                word.expands |= matches!(c, '$' | '`' | '*' | '?' | '[')
                    || c == '~'
                        && (word.text.is_empty()
                            || word.output().is_some_and(|(_, tail)| tail.is_empty()));
                word.text.push(c);
            }
        }
        i += read;
    }
    reading.end_piece(Joint::None);
    reading.pieces
}

/// The marks that a `\` before them makes part of a word; before any other it stands for itself,
/// as in a Windows path.
const ESCAPED: &str = "'\" ;&|()#";

/// Where the quote that opens at `open` of `source` closes: at its end where nothing closes it.
/// Within double quotes, a `\` keeps the mark after it from closing them.
fn closing_quote(source: &[char], open: usize) -> usize {
    let quote = source[open];
    let mut at = open + 1;
    while at < source.len() && source[at] != quote {
        at += if quote == '"' && source[at] == '\\' {
            2
        } else {
            1
        };
    }
    at.min(source.len())
}

/// The simple commands of a shell command, as [`pieces_of`] splits it, each as its words.
pub fn commands_of(command: &str) -> Vec<Vec<Word>> {
    let pieces = pieces_of(command).into_iter();
    pieces.map(|piece| piece.words).collect()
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

/// Whether `word` reads as setting a shell variable, however it is quoted: `NAME=value`, and
/// `NAME+=value` and `NAME[at]=value`, whose value may be private.
fn sets_variable(word: &str) -> bool {
    word.split_once('=').is_some_and(|(set, _)| {
        let set = set.strip_suffix('+').unwrap_or(set);
        is_name(set.split_once('[').map_or(set, |(name, _)| name))
    })
}

/// The programs the simple commands run, each named once, in the order they run: each one's
/// first word after any environment assignments, and none of the words after it, nor any value
/// assigned. A command that only assigns variables, and a subshell's `(` and `)`, run none.
pub fn programs(commands: &[Vec<Word>]) -> Vec<String> {
    let mut programs: Vec<String> = Vec::new();
    for words in commands {
        let Some(first) = words.iter().find(|word| !sets_variable(&word.text)) else {
            continue;
        };
        let subshell = !first.quoted && (first.text == "(" || first.text == ")");
        let program = first.output().map_or(first.text.as_str(), |(name, _)| name);
        if !subshell && !program.is_empty() && !programs.iter().any(|name| name == program) {
            programs.push(program.to_owned());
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
