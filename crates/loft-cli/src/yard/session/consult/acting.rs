//! Whom the `loft yard` commands of a shell call act for: the host, the session and the subagent
//! that each names as the agent that runs it, with the program and the arguments it takes from
//! shell variables set earlier in the same call. Where the words do not tell, the command is left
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

/// The words after which comes a value and never an option, so that a value not told there hides
/// no `--agent`.
const BEFORE_VALUES: [&str; 7] = [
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

/// Whom each of the simple commands that runs a writing `loft yard` command acts for, in the
/// order they run.
pub fn acts_for(commands: &[Vec<Word>]) -> Vec<ActsFor> {
    let mut variables = HashMap::new();
    let mut found = Vec::new();
    for words in commands {
        match set(words) {
            Some(values) => variables.extend(values),
            None => found.extend(read(&told(words, &variables))),
        }
    }
    found
}

/// The variables a simple command sets, where it does nothing else: `NAME=value`, quoted or not,
/// and `export NAME=value`.
fn set(words: &[Word]) -> Option<Vec<(String, String)>> {
    let words = match words.split_first() {
        Some((first, rest)) if first.text == "export" => rest,
        _ => words,
    };
    words
        .iter()
        .map(|word| assignment(&word.text))
        .map(|set| set.map(|(name, value)| (name.to_owned(), value.to_owned())))
        .collect()
}

/// The program and the arguments of a simple command, past the shell's own words and the
/// variables set for it alone.
fn told(words: &[Word], variables: &HashMap<String, String>) -> Vec<Told> {
    words
        .iter()
        .skip_while(|word| BEFORE_COMMANDS.contains(&word.text.as_str()))
        .skip_while(|word| assignment(&word.text).is_some())
        .enumerate()
        .flat_map(|(at, word)| put_in(&word.text, at == 0, variables))
        .collect()
}

/// The words that `text` stands for. A variable that holds the program or options is split at its
/// spaces, as a shell splits it; any other is one value.
fn put_in(text: &str, program: bool, variables: &HashMap<String, String>) -> Vec<Told> {
    let held = |name: &str| variables.get(name).filter(|value| is_plain(value));
    if let Some(name) = variable(text) {
        return match held(name) {
            Some(value) if program || value.starts_with('-') => value
                .split_whitespace()
                .map(|part| Some(part.to_owned()))
                .collect(),
            value => vec![value.cloned()],
        };
    }
    if let Some((option, value)) = text.split_once('=')
        && option.starts_with("--")
        && let Some(name) = variable(value)
    {
        return vec![held(name).map(|value| format!("{option}={value}"))];
    }
    vec![is_plain(text).then(|| text.to_owned())]
}

/// The name of the variable that `word` is alone: `$NAME`, `${NAME}`, or zsh's `${=NAME}`, which
/// splits its value.
fn variable(word: &str) -> Option<&str> {
    variable_name(word).or_else(|| {
        let name = word.strip_prefix("${=")?.strip_suffix('}')?;
        is_name(name).then_some(name)
    })
}

/// Whether a shell takes `text` as it stands, with nothing to put in.
fn is_plain(text: &str) -> bool {
    !text.contains(['$', '`'])
}

/// Whom the command made of `words` acts for, where it runs a writing `loft yard` command and
/// its words tell.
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
    if !WRITES.contains(&command) {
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
