//! A session's prompt as T3 Code writes the one it sends a child: the sender line, which says that
//! an agent sent it, the role line, where the launcher gave the child a role other than
//! `general`, and the launcher's task word for word. Grok Build is given it within T3 Code's own
//! instructions, in tags. Before a task that opens with a command T3 Code writes no sender line.

use yardlog::Delegate;

/// How the sender line opens and ends, around the id of the thread that sent the prompt and the
/// environment of one on another machine.
const SENDER: (&str, &str) = (
    "[T3 Code: the agent in T3 thread \"",
    "sent this message, not the user.]",
);

/// The role line, around the role.
const ROLE: (&str, &str) = ("Act as the ", " sub-agent for this task.");

/// The tags that hold what T3 Code sends within what surrounds it, the innermost first.
const TAGS: [&str; 2] = ["user_request", "user_query"];

/// A prompt, as far as it tells who sent it and with what task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt<'a> {
    /// Whether the sender line stands first.
    sent: bool,
    role: Option<&'a str>,
    /// What may hold the task: the text after the lines T3 Code wrote, and where the role line is
    /// one of them, the text from it on, since a task may open with such a line itself.
    texts: Vec<&'a str>,
}

impl<'a> Prompt<'a> {
    /// What `text` tells: none where no agent can have sent it, since it has no sender line and
    /// does not open with a command.
    pub fn read(text: &'a str) -> Option<Self> {
        let text = within(text);
        let Some(rest) = after_sender(text) else {
            return opens_with_command(text).then(|| Self {
                sent: false,
                role: None,
                texts: vec![text],
            });
        };
        let (role, task) = after_role(rest).unzip();
        Some(Self {
            sent: true,
            role,
            texts: std::iter::once(rest).chain(task).collect(),
        })
    }

    /// The delegate the prompt starts where no launch holds its task: one whose launcher is not
    /// known, in the role the role line gives; none without the sender line, which alone then says
    /// that an agent sent it.
    pub fn unknown(&self) -> Option<Delegate> {
        self.sent.then(|| Delegate {
            launcher: None,
            role: self.role.map(ToOwned::to_owned),
        })
    }

    /// The texts of `length` bytes that may be the prompt's whole task: with nothing after them but
    /// a tag that closes.
    pub fn tasks(&self, length: usize) -> impl Iterator<Item = &'a str> {
        self.texts.iter().filter_map(move |text| {
            let (task, rest) = text.split_at_checked(length)?;
            let rest = rest.trim_start();
            let closes = |tag: &&str| {
                let closed = rest
                    .strip_prefix("</")
                    .and_then(|rest| rest.strip_prefix(*tag));
                closed.is_some_and(|rest| rest.starts_with('>'))
            };
            (rest.is_empty() || TAGS.iter().any(closes)).then_some(task)
        })
    }
}

/// What the tags around `text` hold, or `text` itself where none opens it.
fn within(text: &str) -> &str {
    let text = text.trim_start();
    if !text.starts_with('<') {
        return text;
    }
    let held = TAGS.iter().find_map(|tag| {
        let opens = format!("<{tag}>");
        text.split_once(&opens).map(|(_, held)| held)
    });
    held.unwrap_or(text).trim_start()
}

/// What follows the sender line that opens `text`.
fn after_sender(text: &str) -> Option<&str> {
    let (line, rest) = text.split_once('\n')?;
    let line = line.trim_end();
    (line.starts_with(SENDER.0) && line.ends_with(SENDER.1)).then(|| rest.trim_start())
}

/// The role the role line that opens `text` gives, and what follows the line.
fn after_role(text: &str) -> Option<(&str, &str)> {
    let (line, rest) = text.split_once('\n')?;
    let role = line.trim_end().strip_prefix(ROLE.0)?;
    Some((role.strip_suffix(ROLE.1)?, rest.trim_start()))
}

/// Whether `text` opens with a command, such as `/review` or `$loft:yard`.
fn opens_with_command(text: &str) -> bool {
    text.starts_with('/')
        || text.strip_prefix('$').is_some_and(|name| {
            let is_named = |next: char| next.is_ascii_alphanumeric() || "_:-".contains(next);
            let name = name.split(|next| !is_named(next)).next();
            name.is_some_and(|name| name.bytes().any(|byte| byte.is_ascii_alphabetic()))
        })
}
