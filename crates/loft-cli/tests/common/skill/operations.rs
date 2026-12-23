//! What the `yard` skill of a plugin whose agent uses the command line teaches: its text, and the
//! commands it gives for the operations on Yard Log, which its suite runs as that host's agent does.

use super::disclosure::{disclosed, read};
use super::markdown::{shell_blocks, spans, table};

/// The operations a caller runs on Yard Log.
pub const OPERATIONS: [&str; 6] = ["read", "write", "wait", "withdraw", "close", "published"];

/// A plugin's `yard` skill with its references, each run of white space one space.
pub fn package(root: &str) -> String {
    disclosed(
        &format!("{root}/skills/yard/SKILL.md"),
        &format!("{root}/skills/yard/references"),
    )
}

/// The `loft yard` command the skill at `root` gives for `operation`, from its table.
pub fn command(root: &str, operation: &str) -> String {
    let skill = read(&format!("{root}/skills/yard/SKILL.md"));
    let start = format!("loft yard {operation} ");
    let rows = table(&skill, "Operation").rows;
    let mut commands = rows.iter().map(|row| spans(&row[1])[0]);
    let given = commands.find(|command| command.starts_with(&start));
    given
        .unwrap_or_else(|| panic!("{root} gives no `{operation}`"))
        .to_owned()
}

/// [`command`] with each of `values` in place of its name, which the command has to hold.
pub fn command_with(root: &str, operation: &str, values: &[(&str, &str)]) -> String {
    let given = command(root, operation);
    values.iter().fold(given, |line, (name, value)| {
        assert!(line.contains(name), "{line} lacks {name}");
        line.replace(name, value)
    })
}

/// Asserts that the skill at `root`, with its references, says each of `phrases`.
pub fn says(root: &str, phrases: &[&str]) {
    let text = package(root);
    for phrase in phrases {
        assert!(text.contains(phrase), "{root} omits: {phrase}");
    }
}

/// A stage of the agent's own, with a task and a question for the person.
pub const ASKS: &str = r#"[
    {"id": "work", "kind": "stage", "title": "Work", "status": "active"},
    {"id": "step", "kind": "task", "stage": "work", "title": "Step", "state": "open"},
    {"id": "which", "kind": "question", "stage": "work", "prompt": "Which?", "header": "Which",
     "options": [{"label": "One"}, {"label": "Two"}]}
]"#;

/// The command by which the skill at `root` takes up a task.
pub fn takes_up(root: &str) -> String {
    let skill = read(&format!("{root}/skills/yard/SKILL.md"));
    let blocks = shell_blocks(&skill);
    let given = blocks.into_iter().find(|block| block.contains("assignee"));
    given
        .unwrap_or_else(|| panic!("{root} shows no task taken up"))
        .to_owned()
}
