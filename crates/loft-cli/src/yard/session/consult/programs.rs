//! The programs a shell command runs, as an Assembly's consultation counts them (the Feature
//! "Record an Assembly's checks"): the first word of each simple command after its assignments
//! and redirections, and of each within a `$(…)`, a `<(…)`, backquotes or a subshell. No word of
//! the shell's own grammar is one, nor an argument, an array's element, a pattern of a `case` or
//! the name of a function where it is defined.

use super::readers::simple;
use super::words::{Joint, Piece, Word, is_name, pieces_of};
use super::writes::{checker, unwrapped};

/// The programs `command` runs, each named once, in the order they run, a build or test program
/// under a wrapper such as `timeout` after the wrapper. A command that only assigns variables
/// runs none.
pub fn programs(command: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    };
    let pieces = pieces_of(command);
    let mut reader = Reader::default();
    reader.read(&pieces);
    for (name, words) in reader.calls {
        add(name);
        let Some(call) = simple(words) else { continue };
        let (program, _) = unwrapped(call.program, &call.args);
        if program != call.program && checker(program).is_some() {
            add(program);
        }
    }
    names
}

/// Where the reader stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum At {
    /// Before a command's program: at an assignment, a redirection, a word of the shell's
    /// grammar or the program itself.
    #[default]
    Command,
    /// Among a command's arguments.
    Arguments,
    /// At what a `case` compares, up to its `in`.
    Case,
    /// At a pattern of a `case`, up to the `)` that ends it.
    Pattern,
    /// At the name of the function that `function` defines.
    Name,
    /// Within `[[ … ]]`.
    Condition,
    /// Within the parentheses of an array or an arithmetic expression.
    Values,
}

/// What is open around the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    /// The parenthesis of a subshell or of a function's definition.
    Subshell,
    /// A parenthesis that a word holds, as a `$(…)` or an array's.
    Word,
    /// A backquote, whose command a word holds.
    Backquote,
    Case,
}

/// Reads the pieces of a shell command, one after another, for the commands they run.
#[derive(Default)]
struct Reader<'a> {
    at: At,
    /// What is open, the innermost last, each with where the reader stands once it closes.
    open: Vec<(Open, At)>,
    /// Whether the next word is what a redirection before the program names.
    is_operand: bool,
    /// Whether the last `)` closed a parenthesis that a word holds, which can go on after it.
    is_within_word: bool,
    /// The names of the functions defined so far, whose commands are read where they are defined.
    functions: Vec<&'a str>,
    /// Each command's program, with the command's words from it on.
    calls: Vec<(&'a str, &'a [Word])>,
}

impl<'a> Reader<'a> {
    fn read(&mut self, pieces: &'a [Piece]) {
        for (i, piece) in pieces.iter().enumerate() {
            let goes_on = std::mem::take(&mut self.is_within_word) && piece.glued;
            if piece.is("(") {
                let before = i.checked_sub(1).filter(|_| piece.glued);
                let before = before.and_then(|before| pieces[before].words.last());
                self.opens(before, is_empty_pair(&pieces[i..]));
            } else if piece.is(")") {
                self.closes();
            } else {
                let from = usize::from(goes_on);
                self.words(&piece.words, from, is_empty_pair(&pieces[i + 1..]));
            }
            self.joins(piece);
        }
    }

    /// Reads a piece's `words` from the one at `from`, the last of which names a function where
    /// `defines`.
    fn words(&mut self, words: &'a [Word], from: usize, defines: bool) {
        for at in from..words.len() {
            self.word(&words[at..], defines && at + 1 == words.len());
        }
    }

    /// Opens a `(`: one that goes on the word or the `(` `before` it where there is one, and
    /// that its `)` follows at once, as after a function's name, where `is_empty`.
    fn opens(&mut self, before: Option<&Word>, is_empty: bool) {
        let before = before.filter(|word| !word.quoted);
        let before = before.map_or("", |word| word.text.as_str());
        let (open, within, after) = match self.at {
            at if before.ends_with(['$', '<', '>']) => (Open::Word, At::Command, at),
            // A pattern can open with a parenthesis of its own.
            At::Pattern if before.is_empty() => return,
            At::Command if is_empty => (Open::Subshell, At::Command, At::Command),
            At::Command if before == "(" => (Open::Word, At::Values, At::Values),
            At::Command if !assigns(before) => (Open::Subshell, At::Command, At::Arguments),
            at => (Open::Word, At::Values, at),
        };
        self.is_operand = false;
        self.open.push((open, after));
        self.at = within;
    }

    fn closes(&mut self) {
        if self.at == At::Pattern {
            self.at = At::Command;
            return;
        }
        self.at = At::Arguments;
        while let Some((open, after)) = self.open.pop() {
            if matches!(open, Open::Subshell | Open::Word) {
                self.is_within_word = open == Open::Word;
                self.at = after;
                break;
            }
        }
    }

    /// Goes past what joins `piece` to the next.
    fn joins(&mut self, piece: &Piece) {
        let is_in_case = matches!(self.open.last(), Some((Open::Case, _)));
        // The `|` of `>|` is the redirection's.
        let clobbers =
            (piece.words.last()).is_some_and(|word| !word.quoted && word.text.ends_with('>'));
        self.at = match (piece.joint, self.at) {
            (Joint::None, at) | (_, at @ (At::Case | At::Pattern | At::Condition | At::Values)) => {
                at
            }
            (Joint::Pipe, at) if clobbers => at,
            (Joint::Clause, _) if is_in_case => At::Pattern,
            _ => At::Command,
        };
    }

    /// Reads the first of `words`, which are a piece's from it on, and which names a function
    /// where `is_defined`.
    fn word(&mut self, words: &'a [Word], is_defined: bool) {
        let word = &words[0];
        if std::mem::take(&mut self.is_operand) {
            return;
        }
        if word.quoted || !word.text.contains('`') {
            self.part(&word.text, words, is_defined);
            return;
        }
        for (i, part) in word.text.split('`').enumerate() {
            // What follows a backquoted command goes on the word that holds it.
            let goes_on = i > 0 && self.backquote(word);
            if !goes_on && !part.is_empty() {
                self.part(part, words, false);
            }
        }
    }

    /// Goes past a backquote of `word`: whether it ends a command, rather than opens one.
    fn backquote(&mut self, word: &Word) -> bool {
        if let Some((_, after)) = self.open.pop_if(|(open, _)| *open == Open::Backquote) {
            self.at = after;
            return true;
        }
        let is_program = self.at == At::Command && word.text.starts_with('`');
        let after = if is_program { At::Arguments } else { self.at };
        self.open.push((Open::Backquote, after));
        self.at = At::Command;
        false
    }

    /// Reads `text`, which is the first of `words` or a part of it.
    fn part(&mut self, text: &'a str, words: &'a [Word], is_defined: bool) {
        let is_plain = !words[0].quoted;
        self.at = match self.at {
            At::Command => {
                let grammar = is_plain.then(|| self.grammar(text)).flatten();
                grammar.unwrap_or_else(|| self.command(text, words, is_defined))
            }
            At::Case if is_plain && text == "in" => At::Pattern,
            At::Pattern if is_plain && text == "esac" => self.ends_case(),
            At::Condition if is_plain && text == "]]" => At::Arguments,
            At::Name => {
                self.functions.push(text);
                At::Command
            }
            at => at,
        };
    }

    /// Where the reader stands after `text`, a word of the shell's grammar where a command can
    /// begin; none for any other word.
    fn grammar(&mut self, text: &str) -> Option<At> {
        Some(match text {
            "!" | "{" | "if" | "then" | "elif" | "else" | "while" | "until" | "do" | "time" => {
                At::Command
            }
            "}" | "fi" | "done" | "for" | "select" | "in" | "[" => At::Arguments,
            "case" => {
                self.open.push((Open::Case, At::Arguments));
                At::Case
            }
            "esac" => self.ends_case(),
            "function" => At::Name,
            "[[" => At::Condition,
            _ => return None,
        })
    }

    fn ends_case(&mut self) -> At {
        self.open.pop_if(|(open, _)| *open == Open::Case);
        At::Arguments
    }

    /// Where the reader stands after `text`, the first of `words` or a part of it, where a
    /// command begins: past its program, or before it still.
    fn command(&mut self, text: &'a str, words: &'a [Word], is_defined: bool) -> At {
        let redirection = text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '&');
        if redirection.starts_with(['<', '>']) {
            self.is_operand = (redirection.trim_start_matches(['<', '>', '&', '-'])).is_empty();
            return At::Command;
        }
        if is_defined {
            self.functions.push(text);
            return At::Command;
        }
        // An option before the program is of a word such as `time`.
        if assigns(text) || (text.starts_with('-') && !words[0].quoted) {
            return At::Command;
        }
        let whole = words[0].output().filter(|_| words[0].text == text);
        let name = whole.map_or(text, |(name, _)| name);
        // The name of a program that a `$(…)` gives is not known.
        if !name.ends_with('$') && !self.functions.contains(&name) {
            self.calls.push((name, words));
        }
        At::Arguments
    }
}

/// Whether `pieces` begin with a `(` that its `)` follows at once.
fn is_empty_pair(pieces: &[Piece]) -> bool {
    matches!(pieces, [open, close, ..] if open.is("(") && close.is(")"))
}

/// Whether `word` reads as setting a shell variable, however it is quoted: `NAME=value`, and
/// `NAME+=value` and `NAME[at]=value`, whose value may be private.
fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(set, _)| {
        let set = set.strip_suffix('+').unwrap_or(set);
        is_name(set.split_once('[').map_or(set, |(name, _)| name))
    })
}

#[cfg(test)]
mod tests {
    use super::programs;

    /// Holds each command of `cases` to the programs beside it.
    fn hold(cases: &[(&str, &[&str])]) {
        for (command, expected) in cases {
            assert_eq!(&programs(command), expected, "{command}");
        }
    }

    #[test]
    fn a_word_of_the_shell_s_grammar_is_no_program_and_the_command_after_it_is_counted() {
        hold(&[
            ("for f in a b; do cargo fmt $f; done", &["cargo"]),
            ("for f in a b\ndo\n  jq . $f\ndone | sort", &["jq", "sort"]),
            (
                "while read -r x; do echo $x; done < list",
                &["read", "echo"],
            ),
            ("until ! curl x; do sleep 1; done", &["curl", "sleep"]),
            (
                "if [ -f a ]; then git add a; elif test -d b; then ls; else rm c; fi | tee log",
                &["git", "test", "ls", "rm", "tee"],
            ),
            ("{ make; make test; } > log 2>&1", &["make"]),
            ("[[ $a == b || ( -f cat ) ]] && grep x y", &["grep"]),
            ("time -p cargo test", &["cargo"]),
            ("for ((i=0; i<3; i++)); do seq $i; done", &["seq"]),
            ("((n > 1)) && wc a", &["wc"]),
            ("'if' x; \"for\" y", &["if", "for"]),
        ]);
    }

    #[test]
    fn a_word_after_a_command_that_another_holds_is_that_other_s_argument() {
        hold(&[
            (
                "sh accept.sh $(for l in $(seq 3); do awk x; done | grep -o y) 01a2 b",
                &["sh", "seq", "awk", "grep"],
            ),
            (
                "git show $(git ls-tree HEAD | head -1) crates/a.rs; ls",
                &["git", "head", "ls"],
            ),
            ("diff <(sort a) <(jq . b) extra", &["diff", "sort", "jq"]),
            ("while read x; do :; done < <(rg y) z", &["read", ":", "rg"]),
            ("echo `date +%s` later; ls", &["echo", "date", "ls"]),
            ("echo $((1 + 2)) three $(( (1 + 2) * 3 )) x", &["echo"]),
            ("$(which loft) check --all", &["which"]),
            ("$(brew --prefix)/bin/jq . a", &["brew"]),
            ("(cd a && ls) > out; pwd", &["cd", "ls", "pwd"]),
        ]);
    }

    #[test]
    fn a_command_after_a_value_that_another_gives_is_counted() {
        hold(&[
            ("TARGET=$(pwd)/target cargo build", &["pwd", "cargo"]),
            ("X=`git rev-parse HEAD` cargo build", &["git", "cargo"]),
            ("A=$(date) B=2 make all", &["date", "make"]),
            ("2>/dev/null ls a; > out cat b", &["ls", "cat"]),
            ("> $(mktemp) cat b", &["mktemp", "cat"]),
        ]);
    }

    #[test]
    fn an_array_s_element_a_case_s_pattern_a_defined_name_and_a_file_written_are_no_programs() {
        hold(&[
            ("args+=(--accept $k one); loft check", &["loft"]),
            ("files=(\n  a.rs\n  b.rs\n)\nwc ${files[@]}", &["wc"]),
            ("all=($(ls) one) sort", &["ls", "sort"]),
            ("declare -a x=(a b) y z=() w; ls", &["declare", "ls"]),
            (
                "case $1 in a|b) cargo fmt;; (c) make\n;; *)ls; pwd ;; esac; jq .",
                &["cargo", "make", "ls", "pwd", "jq"],
            ),
            ("$(case x in a) date;; esac) y", &["date"]),
            ("f() { git log; }; f one | sort", &["git", "sort"]),
            ("f(){ git log; }\nf", &["git"]),
            ("function f { git log; }; f one", &["git"]),
            ("cat a >| b; sort c >| d e", &["cat", "sort"]),
        ]);
    }

    #[test]
    fn a_build_program_under_a_wrapper_is_counted_after_the_wrapper() {
        hold(&[
            ("timeout 120 cargo test > log", &["timeout", "cargo"]),
            (
                "if ! env A=1 npm test; then exit; fi",
                &["env", "npm", "exit"],
            ),
        ]);
    }
}
