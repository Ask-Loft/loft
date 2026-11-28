//! The commits a guard could not read whole before they ran (the Feature "Guard each mode"):
//! before a shell call that runs no commit the guard reads whole, a hook keeps the commit
//! checked out; after it, a commit made since that holds files under `spec/` and files elsewhere
//! is kept as a breach, recorded whatever the repository's level, since it is already made.

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde::{Deserialize, Serialize};
use yardlog::Agent;
use yardlog::guards::{self, Action, Facts, File, Rule};
use yardlog_store::home::Home;

use super::{Call, Judged, UNHEARD, level, open_log, replay};
use crate::yard::consult::Commit;

/// What a hook keeps before a shell call: the directory it watches and the commit checked out
/// there, none before the first commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub dir: String,
    pub head: Option<String>,
}

/// What a hook does before a shell call that runs `commit`, or none, from `dir`: the commit to
/// judge before it runs, where the guard reads any of it, and the directory to watch, where the
/// guard does not read it whole.
pub fn shell_call(commit: Option<Commit>, dir: &Path) -> (Option<Call>, Option<PathBuf>) {
    match commit {
        None => (None, Some(dir.to_owned())),
        Some(commit) if commit.read_whole() => (Some(Call::Commit(commit)), None),
        Some(commit) => {
            let watched = PathBuf::from(&commit.dir);
            // An amend holds at least what it is given; pathspecs in a file leave nothing read.
            let call = (!commit.from_file).then_some(Call::Commit(commit));
            (call, Some(watched))
        }
    }
}

/// The commit checked out in `dir`, kept before a shell call; none outside a repository.
pub fn before(dir: &Path) -> Option<Before> {
    let head = GitCommand::default().head(dir).ok()?;
    Some(Before {
        dir: dir.display().to_string(),
        head,
    })
}

/// The breach of the commit `agent` made since `before`, where one was made and holds files
/// under `spec/` and files elsewhere in a tree whose Yard Log is open.
pub fn after(agent: &Agent, before: &Before) -> Option<Judged> {
    let git = GitCommand::default();
    let dir = Path::new(&before.dir);
    let head = git.head(dir).ok()??;
    if before.head.as_ref() == Some(&head) {
        return None;
    }
    let paths = git.head_files(dir).ok()?;
    let action = Action::Commit {
        files: paths.iter().map(|path| File::relative(path)).collect(),
        left_behind: Vec::new(),
    };
    if action.inert() {
        return None;
    }
    let (log, root) = open_log(None, agent, dir)?;
    let mode = Home::from_env().map_or(UNHEARD.mode, |home| replay(&home, agent, &log).mode);
    let breach = guards::judge(mode, &action, Facts::default())
        .filter(|breach| breach.rule == Rule::SpecAndCodeInOneCommit)?;
    let (level, _) = level(&root);
    Some(Judged {
        breach,
        level,
        made: true,
    })
}
