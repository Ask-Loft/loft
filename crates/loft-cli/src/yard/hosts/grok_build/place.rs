//! Where a hook of either Grok Build client happened, by real paths: the Agents Window's one
//! workspace root, and the Terminal UI's `cwd`, which lies in its workspace. Either client may
//! tell of the end of a turn, and the Terminal UI of a session's, once that directory is gone: such
//! an end says only where it lay, through every link that is left, and the Terminal UI's `cwd` is
//! held all the same to have lain in an absolute workspace.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::event::Event;
use super::fields::{Fields, Result};
use crate::yard::hosts::translator::is_top;

/// Why a Terminal UI hook that happened outside its workspace is refused.
const OUTSIDE: &str = "the hook's working directory lies outside its workspace";

/// Why a hook whose directory cannot be told is refused.
const UNPLACED: &str = "the hook names no absolute working directory that exists";

/// The most links followed to where a directory that is gone was.
pub const LINKS: u8 = 40;

/// Where a hook happened, as far as it tells.
pub enum Where {
    /// By real paths, so that a link changed since leads nowhere else.
    At(Place),
    /// In a workspace or a directory that is gone as a turn or its session ends, which lay here.
    Gone(PathBuf),
    /// The Agents Window names no workspace root or several, or ends a conversation, whose
    /// workspace may be gone.
    Unsaid,
}

impl Where {
    pub const fn at(&self) -> Option<&Place> {
        match self {
            Self::At(place) => Some(place),
            Self::Gone(_) | Self::Unsaid => None,
        }
    }
}

pub struct Place {
    /// The one root of the session's workspace.
    pub root: PathBuf,
    /// The directory the hook gives the session within it.
    pub dir: PathBuf,
}

impl Place {
    /// Whether the directory lies in a repository, or a worktree of one, within the root.
    pub fn in_another_repository(&self) -> bool {
        let mut below = self.dir.ancestors().take_while(|dir| *dir != self.root);
        below.any(is_top)
    }
}

/// Where a session of the Agents Window works: its only workspace root, and nowhere certain where
/// it has no root or several.
pub fn window(hook: &Fields, event: Event) -> Result<Where> {
    let Some(roots) = hook.get("workspace_roots") else {
        return Ok(Where::Unsaid);
    };
    let roots = roots.as_array().ok_or(UNPLACED)?;
    let roots: Vec<&Path> = roots.iter().map(absolute).collect::<Result<_>>()?;
    let [root] = roots[..] else {
        return Ok(Where::Unsaid);
    };
    if event == Event::SessionEnd {
        return Ok(Where::Unsaid);
    }
    if event.ends() && !root.is_dir() {
        return reached(root, LINKS).map(Where::Gone).ok_or(UNPLACED);
    }
    let root = real(root)?;
    let dir = root.clone();
    Ok(Where::At(Place { root, dir }))
}

/// Where a session of the Terminal UI works: its `cwd`, which lies in its workspace. A tool call's
/// `cwd` is the directory the call runs in, which may lie outside the workspace or be gone by the
/// call's end: the session is still where its workspace is.
pub fn terminal(hook: &Fields, event: Event) -> Result<Where> {
    let named = |field: &str| hook.get(field).ok_or(UNPLACED).and_then(absolute);
    let (cwd, root) = (named("cwd")?, named("workspaceRoot")?);
    if event.ends() && !(cwd.is_dir() && root.is_dir()) {
        let lay = reached(cwd, LINKS).zip(reached(root, LINKS));
        let lay = lay.filter(|(cwd, root)| cwd.starts_with(root));
        return lay.map(|(cwd, _)| Where::Gone(cwd)).ok_or(OUTSIDE);
    }
    let root = real(root)?;
    let dir = real(cwd).and_then(|dir| {
        let within = dir.starts_with(&root);
        within.then_some(dir).ok_or(OUTSIDE)
    });
    let dir = match event {
        Event::Tool(_) => dir.unwrap_or_else(|_| root.clone()),
        _ => dir?,
    };
    Ok(Where::At(Place { root, dir }))
}

fn absolute(path: &Value) -> Result<&Path> {
    let path = path.as_str().map(Path::new);
    path.filter(|path| path.is_absolute()).ok_or(UNPLACED)
}

/// The directory `path` by its real path, every link and `..` in it resolved.
fn real(path: &Path) -> Result<PathBuf> {
    let real = path.canonicalize().ok();
    real.filter(|real| real.is_dir() && real.to_str().is_some())
        .ok_or(UNPLACED)
}

/// Where `path`, part of which may be gone, leads: what of it exists by its real path, and each link
/// to what is gone followed to there, at most `links` of them; none where it steps up out of a
/// directory that is gone, which could have been anywhere.
pub fn reached(path: &Path, links: u8) -> Option<PathBuf> {
    if let Ok(real) = path.canonicalize() {
        return Some(real);
    }
    let (above, name) = (path.parent()?, path.file_name()?);
    let above = reached(above, links)?;
    let here = above.join(name);
    match here.read_link() {
        Ok(to) => reached(&above.join(to), links.checked_sub(1)?),
        Err(_) => Some(here),
    }
}
