//! The tool call a hook of either client names: the tool, the client's id for the call, and the
//! shell command, edit or read it sets out to do, from the directory it runs in. Each may be given
//! under several names, which must agree. What a hook leaves out, or cuts short, names nothing: a
//! guard is given no command and no path that the client did not give whole.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::fields::{Fields, Result, id, one, text};
use crate::yard::hosts::translator::{Code, Ended, Files, Launch, Tool, Work};
use crate::yard::working_tree::real;

/// The most characters of a tool's name.
const NAME: usize = 128;

/// How the Terminal UI ends the text it cuts out of a tool's input.
const CUT: &str = "[truncated]";

/// How far an event has moved its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Begins,
    Ran,
    Failed,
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
    /// The agent that the call has T3 Code launch, where it does.
    pub launch: Option<Launch>,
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
        let launch = input.and_then(|input| Launch::read(name, input));
        let input = Input {
            fields: input.and_then(Value::as_object),
            cut: hook.get("toolInputTruncated") == Some(&Value::Bool(true)),
        };
        let launch = launch.and_then(|launch| launch.uncut(|text| input.is_whole(text)));
        let kind = name.and_then(kind);
        let work = match kind {
            Some(kind) => work(kind, &input, &directory(hook, kind, &input, from)?)?,
            None => Work::Other,
        };
        let shell = kind == Some(Kind::Shell);
        let code = code(hook, shell);
        Ok(Self {
            tool: Tool::new(name, call.and_then(id)),
            work,
            ended: Ended {
                failed: failed(hook, code, moved),
                shell,
                exit: exit(code, moved).filter(|_| !in_background(&input)),
            },
            launch,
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
        self.is_whole(text).then_some(text)
    }

    /// Whether the client gave `text`, of the input, whole.
    fn is_whole(&self, text: &str) -> bool {
        !self.cut || !text.ends_with(CUT)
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
        // One cut short names no command, and is watched where it runs all the same.
        return Ok(Work::shell(command, Some(from)));
    }
    let paths = path(input, dir)?.map(str::to_owned).into_iter().collect();
    let files = Files { paths, from };
    Ok(match kind {
        Kind::Read => Work::Read(files),
        _ => Work::Edit(files),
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

/// Whether the call failed, where the hook says so: by its event, or by the exit `code` of a shell
/// command that ran. The Terminal UI tells of any other failure only in prose.
fn failed(hook: &Fields, code: Code, moved: Moved) -> Option<bool> {
    if moved != Moved::Ran {
        return Some(moved == Moved::Failed);
    }
    match code {
        Code::Is(code) => Some(code != 0),
        Code::Unclear => None,
        // The Agents Window tells of a call that failed by another event.
        Code::Unsaid => hook.contains_key("tool_output").then_some(false),
    }
}

/// The exit code a shell call that is over ended with, where its `code` is clear: not a 0 of a call
/// that failed. The Agents Window supplies none of a command that failed.
fn exit(code: Code, moved: Moved) -> Option<i64> {
    let code = code.plain()?;
    let fits = match moved {
        Moved::Begins => false,
        Moved::Ran => true,
        Moved::Failed => code != 0,
    };
    fits.then_some(code)
}

/// The exit code that a hook of a `shell` call holds, the one thing read of its results, some of
/// which are JSON in a text.
fn code(hook: &Fields, shell: bool) -> Code {
    let results = ["tool_output", "toolResult", "tool_response"];
    let results = results.into_iter().filter(|_| shell);
    let codes = results.filter_map(|field| {
        let result = hook.get(field)?;
        let text = result.as_str();
        let read = text.and_then(|text| serde_json::from_str(text).ok());
        Some(Code::of(read.as_ref().unwrap_or(result)))
    });
    codes.fold(Code::Unsaid, Code::and)
}

/// Whether a shell call's `input` sends the command to the background, so that the call's end tells
/// of its start alone.
fn in_background(input: &Input) -> bool {
    ["background", "is_background", "run_in_background"]
        .iter()
        .any(|name| input.get(name) == Some(&Value::Bool(true)))
}
