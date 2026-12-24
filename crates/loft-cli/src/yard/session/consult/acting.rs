//! Whom the `loft yard` commands of a shell call act for: the host, the session and the subagent
//! that each names as the agent that runs it, with the program and the arguments it takes from
//! shell variables that its host sets or that are set earlier in the same call. Where the words do not tell, the command is left
//! out: nothing is guessed. Pure: no command is run and no file is read.

use std::collections::HashMap;

use yardlog::actor::act::CLAUDE_CODE;

use super::words::{Word, assignment, is_loft, is_name, variable_name};

/// The `loft yard` commands that write to Yard Log as the agent they name.
const WRITES: [&str; 6] = [
    "write",
    "task",
    "withdraw",
    "close",
    "published",
    "assembly",
];

/// The option by which `loft yard read` records, as the agent it names, what that agent has read.
const MARKS_READ: &str = "--mark-read";

/// The words after which comes a value and never an option, so that a value not told there hides
/// no `--agent`.
const BEFORE_VALUES: [&str; 8] = [
    "--branch",
    "--host",
    "--input",
    "--port",
    "--session",
    "--submission",
    "--tree",
    "task",
];

/// The words a shell reads before the command that follows them.
const BEFORE_COMMANDS: [&str; 7] = ["!", "do", "else", "if", "then", "while", "{"];

/// A word after the shell's variables are put in; none where the call does not tell it.
type Told = Option<String>;

/// An option whose value, or whose absence, the words do not tell.
struct Untold;

/// Whom a `loft yard` command acts for: the subagent it names, else its session's main agent.
#[derive(Debug, PartialEq, Eq)]
pub struct ActsFor {
    pub command: String,
    /// The host it names, or the one a command that names none acts for; none where the words do
    /// not tell.
    pub host: Option<String>,
    pub session: String,
    pub agent: Option<String>,
}

/// Whom each of the simple commands that writes to Yard Log, or marks it read with `read`, acts for,
/// in the order they run, in a shell whose host `set` a variable, by its name and value, or none.
pub fn acts_for(commands: &[Vec<Word>], set: Option<(&str, &str)>) -> Vec<ActsFor> {
    let set = set.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let mut variables: HashMap<_, _> = set.into_iter().collect();
    let mut found = Vec::new();
    for words in commands {
        if let Some(values) = assigned(words, &variables) {
            variables.extend(values);
            continue;
        }
        match &words[..] {
            [first, unset @ ..] if first.text == "unset" => {
                variables.retain(|name, _| unset.iter().all(|word| word.text != *name));
            }
            words => found.extend(read(&told(words, &variables))),
        }
    }
    found
}

/// The variables a simple command sets, where it does nothing else: `NAME=value`, quoted or not,
/// and `export NAME=value`. One set to another variable alone takes what that one holds.
fn assigned(words: &[Word], variables: &HashMap<String, String>) -> Option<Vec<(String, String)>> {
    let words = match words.split_first() {
        Some((first, rest)) if first.text == "export" => rest,
        _ => words,
    };
    let set = words.iter().map(|word| {
        let (name, value) = assignment(&word.text)?;
        let named = variable(value).filter(|_| !word.literal);
        let held = named.and_then(|named| named.held(variables));
        Some((name.to_owned(), held.unwrap_or(value).to_owned()))
    });
    set.collect()
}

/// The program and the arguments of a simple command, past the shell's own words and the
/// variables set for it alone.
fn told(words: &[Word], variables: &HashMap<String, String>) -> Vec<Told> {
    words
        .iter()
        .skip_while(|word| BEFORE_COMMANDS.contains(&word.text.as_str()))
        .skip_while(|word| assignment(&word.text).is_some())
        .enumerate()
        .flat_map(|(at, word)| put_in(word, at == 0, variables))
        .collect()
}

/// The words that `word` stands for. A variable that holds the program or options is split at its
/// spaces, as a shell splits it; any other is one value.
fn put_in(word: &Word, program: bool, variables: &HashMap<String, String>) -> Vec<Told> {
    let text = word.text.as_str();
    if word.literal {
        return vec![None];
    }
    if let Some(named) = variable(text) {
        return match named.held(variables) {
            Some(value) if program || value.starts_with('-') => value
                .split_whitespace()
                .map(|part| Some(part.to_owned()))
                .collect(),
            value => vec![value.map(str::to_owned)],
        };
    }
    if let Some((option, value)) = text.split_once('=')
        && option.starts_with("--")
        && let Some(named) = variable(value)
    {
        let value = named.held(variables);
        return vec![value.map(|value| format!("{option}={value}"))];
    }
    vec![is_plain(text).then(|| text.to_owned())]
}

/// A variable that a word is alone.
struct Named<'a> {
    name: &'a str,
    /// Whether the shell puts in what it holds only where it holds something, as `${NAME:?}`.
    checked: bool,
}

impl Named<'_> {
    /// What the variable holds, where `variables` tells it and the shell puts it in.
    fn held<'a>(&self, variables: &'a HashMap<String, String>) -> Option<&'a str> {
        let value = variables.get(self.name)?;
        (is_plain(value) && !(self.checked && value.is_empty())).then_some(value)
    }
}

/// The variable that `word` is alone: `$NAME`, `${NAME}`, zsh's `${=NAME}`, which splits its value,
/// or one the shell stops at where it is not set, `${NAME:?}` or `${NAME?}`, with a message or none.
fn variable(word: &str) -> Option<Named<'_>> {
    if let Some(name) = variable_name(word) {
        let checked = false;
        return Some(Named { name, checked });
    }
    let braced = word.strip_prefix("${")?.strip_suffix('}')?;
    let (name, checked) = match (braced.strip_prefix('='), braced.split_once('?')) {
        (Some(name), _) => (name, false),
        (None, Some((name, message))) if !message.contains('}') => {
            (name.strip_suffix(':').unwrap_or(name), true)
        }
        _ => return None,
    };
    is_name(name).then_some(Named { name, checked })
}

/// Whether a shell takes `text` as it stands, with nothing to put in.
fn is_plain(text: &str) -> bool {
    !text.contains(['$', '`'])
}

/// Whom the command made of `words` acts for, where it runs a writing `loft yard` command, or a read
/// that marks what it read, and its words tell.
fn read(words: &[Told]) -> Option<ActsFor> {
    let (program, words) = words.split_first()?;
    if !is_loft(program.as_deref()?) {
        return None;
    }
    let mut named = words
        .iter()
        .map(Option::as_deref)
        .skip_while(|word| word.is_some_and(|word| word.starts_with('-')));
    if named.next()?? != "yard" {
        return None;
    }
    let command = named.next()??;
    let marks_read = command == "read" && words.iter().flatten().any(|word| word == MARKS_READ);
    if !marks_read && !WRITES.contains(&command) {
        return None;
    }
    let value = |option| given(words, option).ok();
    Some(ActsFor {
        command: command.to_owned(),
        // A host the words do not tell leaves the session and the agent they name as they are.
        host: value("--host").map(|host| host.unwrap_or(CLAUDE_CODE).to_owned()),
        session: value("--session")??.to_owned(),
        agent: value("--agent")?.map(ToOwned::to_owned),
    })
}

/// The value `words` give `option`, as `--option value` or `--option=value`; none where they
/// give it none.
fn given<'a>(words: &'a [Told], option: &str) -> Result<Option<&'a str>, Untold> {
    for (at, word) in words.iter().enumerate() {
        let Some(word) = word.as_deref() else {
            continue;
        };
        if word == option {
            let value = words.get(at + 1).and_then(Option::as_deref);
            return value.map(Some).ok_or(Untold);
        }
        if let Some(value) = word.strip_prefix(option)
            && let Some(value) = value.strip_prefix('=')
        {
            return Ok(Some(value));
        }
    }
    // A word not told may be the option, unless it stands where a value does.
    let is_value = |at: usize| {
        at.checked_sub(1)
            .and_then(|before| words[before].as_deref())
            .is_some_and(|before| BEFORE_VALUES.contains(&before))
    };
    let hidden = (0..words.len()).any(|at| words[at].is_none() && !is_value(at));
    if hidden { Err(Untold) } else { Ok(None) }
}
