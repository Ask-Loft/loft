//! The tool call a hook of either client names: the tool, the client's id for the call, and the
//! shell command, edit or read it sets out to do, from the directory it runs in. Each may be given
//! under several names, which must agree. What a hook leaves out, or cuts short, names nothing: a
//! guard is given no command and no path that the client did not give whole.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::fields::{Fields, Result, id, one, text};
use crate::yard::hosts::translator::{Edit, Ended, Read, Tool, Work};
use crate::yard::session::consult::{Word, commands_of};
use crate::yard::working_tree::real;

/// The most characters of a tool's name.
const NAME: usize = 128;

/// How the Terminal UI ends the text it cuts out of a tool's input.
const CUT: &str = "[truncated]";

/// How far an event has moved its call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Begins,
    Ran,
    Failed,
}

impl Moved {
    /// What the event `name` of either client tells of its call.
    pub fn of(name: &str) -> Self {
        match name {
            "postToolUse" | "post_tool_use" => Self::Ran,
            "postToolUseFailure" | "post_tool_use_failure" => Self::Failed,
            _ => Self::Begins,
        }
    }
}

/// What a tool of either client does, of those a guard judges or whose reads are classified.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Shell,
    Edit,
    Read,
}

/// The kind of the tool either client calls `name`; none for any other tool.
fn kind(name: &str) -> Option<Kind> {
    match name {
        "Shell" | "run_terminal_command" => Some(Kind::Shell),
        "Write" | "StrReplace" | "Delete" | "write" | "search_replace" => Some(Kind::Edit),
        "Read" | "read_file" => Some(Kind::Read),
        _ => None,
    }
}

pub struct Call<'a> {
    pub tool: Tool<'a>,
    pub work: Work,
    pub ended: Ended,
}

impl<'a> Call<'a> {
    /// The call `hook` names, which `moved` tells of, `from` its workspace's root and the
    /// directory the session works in, where they are certain.
    pub fn read(hook: &'a Fields, from: Option<(&Path, &Path)>, moved: Moved) -> Result<Self> {
        let name = one(hook, ["tool_name", "toolName"], "the hook names two tools")?;
        let name = text(name, "the hook names no valid tool")?.filter(|name| is_name(name));
        let call = one(
            hook,
            ["tool_use_id", "toolUseId"],
            "the hook names two calls",
        )?;
        text(call, "the hook names no valid call")?;
        let input = one(
            hook,
            ["tool_input", "toolInput"],
            "the hook gives two inputs",
        )?;
        let input = Input {
            fields: input.and_then(Value::as_object),
            cut: hook.get("toolInputTruncated") == Some(&Value::Bool(true)),
        };
        let kind = name.and_then(kind);
        let work = match kind {
            Some(kind) => work(kind, &input, &directory(hook, kind, &input, from)?)?,
            None => Work::Other,
        };
        let shell = kind == Some(Kind::Shell);
        Ok(Self {
            tool: Tool::new(name, call.and_then(id)),
            work,
            ended: Ended {
                failed: failed(hook, shell, moved),
                shell,
            },
        })
    }
}

/// A tool's input, as far as the hook gives it.
struct Input<'a> {
    fields: Option<&'a Fields>,
    /// Whether the client says that it cut text out of it.
    cut: bool,
}

impl<'a> Input<'a> {
    fn get(&self, name: &str) -> Option<&'a Value> {
        self.fields?.get(name)
    }

    /// The text of `value` where it is some and the client gave it whole.
    fn whole(&self, value: &'a Value) -> Option<&'a str> {
        let text = value.as_str().filter(|text| !text.trim().is_empty())?;
        (!self.cut || !text.ends_with(CUT)).then_some(text)
    }
}

/// Whether `name` can name a tool, as `MCP:search` does: an activity keeps it as it is.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME && name.bytes().all(|byte| byte.is_ascii_graphic())
}

/// The directory a call runs in, by its real path as far as it exists: the one the hook gives
/// beside the input, and a shell call's input itself, each named from the workspace's root, or
/// else the session's own. Two that differ are refused.
fn directory(
    hook: &Fields,
    kind: Kind,
    input: &Input,
    from: Option<(&Path, &Path)>,
) -> Result<PathBuf> {
    let (root, session) = from.unwrap_or((Path::new("/"), Path::new("/")));
    let of_input = |name| input.get(name).filter(|_| kind == Kind::Shell);
    let given = [
        hook.get("cwd"),
        of_input("cwd"),
        of_input("working_directory"),
    ];
    let mut found: Option<PathBuf> = None;
    for given in given {
        let given = text(given, "the hook names no valid directory of its call")?;
        let Some(given) = given.filter(|dir| !dir.trim().is_empty()) else {
            continue;
        };
        let dir = real(&root.join(given));
        if found.as_ref().is_some_and(|found| *found != dir) {
            return Err("the hook names two directories of its call");
        }
        found = Some(dir);
    }
    Ok(found.unwrap_or_else(|| session.to_owned()))
}

/// What a tool of `kind` sets out to do with `input` in `dir`.
fn work(kind: Kind, input: &Input, dir: &Path) -> Result<Work> {
    let from = dir.display().to_string();
    if kind == Kind::Shell {
        let command = input.get("command").and_then(|value| input.whole(value));
        // The command as its shell runs it, whatever directory the session works in.
        let moves = |text: &str, quoted| Word {
            text: text.to_owned(),
            quoted,
        };
        let mut commands = vec![vec![moves("cd", false), moves(&from, true)]];
        commands.extend(command.map(commands_of).unwrap_or_default());
        return Ok(Work::Shell {
            commands,
            patch: None,
        });
    }
    let paths = path(input, dir)?.map(str::to_owned).into_iter().collect();
    Ok(match kind {
        Kind::Read => Work::Read(Read { paths, from }),
        _ => Work::Edit(Edit { paths, from }),
    })
}

/// The path of the file the call reads or edits, where the client gave it whole: under one name,
/// or under several that lead to one file from `dir`.
fn path<'a>(input: &Input<'a>, dir: &Path) -> Result<Option<&'a str>> {
    let given = ["file_path", "path", "target_file"];
    let mut given = given.iter().filter_map(|name| input.get(name));
    let Some(first) = given.next() else {
        return Ok(None);
    };
    let path = input.whole(first);
    let file = |path: &str| real(&dir.join(path));
    for other in given {
        let agrees = match (path, input.whole(other)) {
            (Some(path), Some(other)) => file(path) == file(other),
            _ => other == first,
        };
        if !agrees {
            return Err("the hook names two files of one call");
        }
    }
    Ok(path)
}

/// Whether the call failed, where the hook says so: by its event, or by the exit code of a shell
/// command that ran, the one thing read of a result. The Terminal UI tells of any other failure
/// only in prose.
fn failed(hook: &Fields, shell: bool, moved: Moved) -> Option<bool> {
    if moved != Moved::Ran {
        return Some(moved == Moved::Failed);
    }
    let code = |field: &str| {
        let result = hook.get(field)?;
        let read = result
            .as_str()
            .and_then(|text| serde_json::from_str(text).ok());
        let result: &Value = read.as_ref().unwrap_or(result);
        ["exitCode", "exit_code"]
            .iter()
            .find_map(|name| result.get(name)?.as_i64())
    };
    let results = ["tool_output", "toolResult", "tool_response"];
    let code = results.into_iter().filter(|_| shell).find_map(code);
    match code {
        Some(code) => Some(code != 0),
        // The Agents Window tells of a call that failed by another event.
        None => hook.contains_key("tool_output").then_some(false),
    }
}
