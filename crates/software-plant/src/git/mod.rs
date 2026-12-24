//! The git simulator: the calls Loft makes of git, answered from a scripted repository the way
//! git answers them, byte for byte, and every other call refused.

use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs};

use serde::{Deserialize, Serialize};

mod base;
mod branch;
mod head;
mod index;
mod launcher;
mod stopped;
mod yard;

pub use base::{Base, BaseCall, BaseFile};
pub use branch::{Branch, BranchCall, Committed};
pub use head::{COMMITS_FORMAT, Changed, Head, HeadCall, Logged, Made};
pub use launcher::ALIAS as LAUNCHER_ALIAS;
pub use stopped::{IndexEntry, LockBlob, Operation, Stopped, StoppedCall};
pub use yard::{Yard, YardCall};

/// The environment variable that names the scenario file the simulator reads.
pub const SCENARIO_ENV: &str = "SOFTWARE_PLANT_GIT_SCENARIO";

/// What git prints, with exit code 128, in a directory outside any repository.
pub const NOT_A_REPOSITORY: &str =
    "fatal: not a git repository (or any of the parent directories): .git\n";

/// What git prints, with exit code 128, for a `config --local` call outside any repository.
pub const LOCAL_OUTSIDE_A_REPOSITORY: &str =
    "fatal: --local can only be used inside a git repository\n";

/// The exit code of a call the simulator does not answer.
pub const UNSCRIPTED: i32 = 2;

/// The environment variable that, set to `0`, stops git taking the locks a call needs only for a
/// side effect, such as the index lock `git status` takes to refresh the index.
pub const OPTIONAL_LOCKS_ENV: &str = "GIT_OPTIONAL_LOCKS";

/// The file, beside the scenario, where the simulator records each lock a call took, one per
/// line.
pub const LOCKS_FILE: &str = "git-locks";

/// The lock `git status` takes in a repository to refresh the index.
pub const INDEX_LOCK: &str = "index.lock";

/// The file, beside the scenario, where the simulator records each call it refused as unscripted,
/// its arguments after `git` joined by spaces, one per line: a test reads it to show that a
/// command never ran a call, such as `git fetch`, which the simulator answers to none.
pub const UNSCRIPTED_FILE: &str = "git-unscripted";

/// The start of what the simulator prints for a call it does not answer.
pub const UNSCRIPTED_MESSAGE: &str = "software-plant: unscripted git call: ";

/// A scripted repository, and the calls that fail instead of answering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GitScenario {
    /// The repository the working directory lies in, or none.
    pub repository: Option<Repository>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<Failure>,
    /// The version each command that runs prints for `<command> --version`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub launchers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Repository {
    /// The working directory's path from the repository's top level: empty at the top level,
    /// `sub/` one directory below it.
    pub prefix: String,
    /// The checked-out branch, or none on a detached HEAD.
    pub branch: Option<String>,
    /// What `git status` reports, each path from the top level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub status: Vec<Entry>,
    /// The files git ignores in the working tree, each path from the top level, which no
    /// status entry and no listing of what a commit would hold names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_files: Vec<String>,
    /// The repository's local configuration, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub config: BTreeMap<String, String>,
    /// A merge or a rebase that stopped on a conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// The directory that stands for `.git`, where installing writes the files a git path names;
    /// `.git` under the top level when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_dir: Option<String>,
    /// What `git merge-base HEAD <revision>` gives each revision, by the revision.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bases: BTreeMap<String, Base>,
    /// The commit checked out, the reflog of `HEAD` and the paths of each scripted commit.
    #[serde(default, skip_serializing_if = "Head::is_empty")]
    pub head: Head,
    /// The commit `git log -1 --format=%H -- loft.lock.json` gives: the last to write the lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_written: Option<String>,
    /// The commits `git log --reverse --format=%H -- loft.lock.json` gives, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lock_history: Vec<String>,
    /// What Yard Client's calls read.
    #[serde(default, skip_serializing_if = "Yard::is_empty")]
    pub yard: Yard,
    /// The commits a branch adds and the files at revisions, which the branch check reads.
    #[serde(default, skip_serializing_if = "Branch::is_empty")]
    pub branch_history: Branch,
}

/// One entry of the porcelain v1 status: its two-letter code and its path, and for a rename or
/// a copy the path it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub code: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// A call Loft makes of git.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Call {
    /// `git rev-parse --show-prefix`
    ShowPrefix,
    /// `git symbolic-ref --quiet --short HEAD`
    CurrentBranch,
    /// `git status --porcelain=v1 -z --untracked-files=all -- <pathspec>…`
    Status,
    /// `git config --local --get <name>`
    ConfigGet,
    /// `git config --local <name> <value>`
    ConfigSet,
    /// A call that reads a stopped merge or rebase.
    Stopped(StoppedCall),
    /// A call that reads the tree at a base commit.
    Base(BaseCall),
    /// `git -c alias.loft-launcher=!<command> --version loft-launcher`
    Launcher,
    /// A call of Yard Client's store.
    Yard(YardCall),
    /// A call that reads what a commit would hold.
    Index(index::IndexCall),
    /// A call that reads the commit checked out.
    Head(HeadCall),
    /// A call that reads a branch's commits and files.
    Branch(BranchCall),
}

/// A call that fails with a scripted exit code and message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Failure {
    pub call: Call,
    pub code: i32,
    pub message: String,
}

/// What the simulator prints and how it exits, the lock the call takes unless optional locks
/// are off, and the configuration name and value the call sets in the scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub optional_lock: Option<&'static str>,
    pub set: Option<(String, String)>,
}

impl Reply {
    fn ok(stdout: impl Into<Vec<u8>>) -> Self {
        Self {
            code: 0,
            stdout: stdout.into(),
            stderr: String::new(),
            optional_lock: None,
            set: None,
        }
    }

    fn fail(code: i32, stderr: impl Into<String>) -> Self {
        Self {
            code,
            stdout: Vec::new(),
            stderr: stderr.into(),
            optional_lock: None,
            set: None,
        }
    }
}

impl GitScenario {
    /// A clean repository, at its top level, on `branch`.
    #[must_use]
    pub fn clean_on(branch: &str) -> Self {
        Self {
            repository: Some(Repository {
                prefix: String::new(),
                branch: Some(branch.to_owned()),
                status: Vec::new(),
                ignored_files: Vec::new(),
                config: BTreeMap::new(),
                stopped: None,
                git_dir: None,
                bases: BTreeMap::new(),
                head: Head::default(),
                lock_written: None,
                lock_history: Vec::new(),
                yard: Yard::default(),
                branch_history: Branch::default(),
            }),
            failures: Vec::new(),
            launchers: BTreeMap::new(),
        }
    }

    /// A directory outside any repository.
    #[must_use]
    pub fn outside_repository() -> Self {
        Self {
            repository: None,
            failures: Vec::new(),
            launchers: BTreeMap::new(),
        }
    }

    /// The same scenario in which `command --version`, run through the shell, prints `version`.
    #[must_use]
    pub fn launcher(mut self, command: &str, version: &str) -> Self {
        self.launchers
            .insert(command.to_owned(), version.to_owned());
        self
    }

    /// The same repository on a detached HEAD.
    #[must_use]
    pub fn detached(mut self) -> Self {
        self.repository_mut().branch = None;
        self
    }

    /// The same repository with the working directory at `prefix` below its top level.
    #[must_use]
    pub fn below(mut self, prefix: &str) -> Self {
        prefix.clone_into(&mut self.repository_mut().prefix);
        self
    }

    /// The same repository with one more status entry, its path from the top level.
    #[must_use]
    pub fn with(mut self, code: &str, path: &str) -> Self {
        self.repository_mut().status.push(Entry {
            code: code.to_owned(),
            path: path.to_owned(),
            from: None,
        });
        self
    }

    /// The same repository with one more file that git ignores, its path from the top level.
    #[must_use]
    pub fn with_ignored_file(mut self, path: &str) -> Self {
        self.repository_mut().ignored_files.push(path.to_owned());
        self
    }

    /// The same repository with a staged rename of `from` to `to`.
    #[must_use]
    pub fn renamed(self, from: &str, to: &str) -> Self {
        self.renamed_as("R ", from, to)
    }

    /// The same repository with a rename of `from` to `to` whose status code is `code`, such as
    /// `RM` for one changed again in the working tree.
    #[must_use]
    pub fn renamed_as(mut self, code: &str, from: &str, to: &str) -> Self {
        self.repository_mut().status.push(Entry {
            code: code.to_owned(),
            path: to.to_owned(),
            from: Some(from.to_owned()),
        });
        self
    }

    /// The same repository with `name` set to `value` in its local configuration.
    #[must_use]
    pub fn with_config(mut self, name: &str, value: &str) -> Self {
        self.repository_mut()
            .config
            .insert(name.to_owned(), value.to_owned());
        self
    }

    /// The same scenario with `call` failing with `code` and `message`.
    #[must_use]
    pub fn failing(mut self, call: Call, code: i32, message: &str) -> Self {
        self.failures.push(Failure {
            call,
            code,
            message: message.to_owned(),
        });
        self
    }

    pub(crate) fn repository_mut(&mut self) -> &mut Repository {
        self.repository
            .as_mut()
            .expect("a scenario inside a repository")
    }

    /// Reads the scenario from the file [`SCENARIO_ENV`] names.
    ///
    /// # Errors
    ///
    /// The variable is unset, or the file cannot be read or parsed.
    pub fn from_env() -> Result<Self, String> {
        let path = env::var_os(SCENARIO_ENV).ok_or_else(|| format!("{SCENARIO_ENV} is not set"))?;
        Self::read(Path::new(&path))
    }

    /// Reads a scenario file.
    ///
    /// # Errors
    ///
    /// The file cannot be read or parsed.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Writes the scenario to `path`.
    ///
    /// # Panics
    ///
    /// The file cannot be written.
    pub fn write(&self, path: &Path) {
        let text = serde_json::to_string_pretty(self).expect("a scenario serializes");
        fs::write(path, text).expect("the scenario file is written");
    }

    /// Answers one call, given its arguments after `git`.
    #[must_use]
    pub fn answer(&self, args: &[String]) -> Reply {
        self.answer_with(args, &[])
    }

    /// Whether the call that `args` make reads its standard input, as `cat-file --batch` does.
    #[must_use]
    pub fn reads_input(args: &[String]) -> bool {
        matches!(parse(args), Some((Call::Base(BaseCall::Batch), _)))
    }

    /// Answers one call, given its arguments after `git` and what it reads on standard input.
    #[must_use]
    pub fn answer_with(&self, args: &[String], input: &[u8]) -> Reply {
        let Some((call, operands)) = parse(args) else {
            return Reply::fail(
                UNSCRIPTED,
                format!("{UNSCRIPTED_MESSAGE}git {}\n", args.join(" ")),
            );
        };
        if let Some(failure) = self.failures.iter().find(|failure| failure.call == call) {
            return Reply::fail(failure.code, failure.message.clone());
        }
        let Some(repository) = &self.repository else {
            return match call {
                // git runs a shell alias outside a repository too.
                Call::Launcher => launcher::answer(&self.launchers, operands[0]),
                Call::ConfigGet | Call::ConfigSet => Reply::fail(128, LOCAL_OUTSIDE_A_REPOSITORY),
                Call::Yard(call) => yard::outside(call),
                _ => Reply::fail(128, NOT_A_REPOSITORY),
            };
        };
        match call {
            Call::ShowPrefix => Reply::ok(format!("{}\n", repository.prefix)),
            Call::CurrentBranch => match &repository.branch {
                Some(branch) => Reply::ok(format!("{branch}\n")),
                None => Reply::fail(1, ""),
            },
            Call::Status => Reply {
                optional_lock: Some(INDEX_LOCK),
                ..Reply::ok(repository.porcelain(&operands))
            },
            Call::ConfigGet => match repository.config.get(operands[0]) {
                Some(value) => Reply::ok(format!("{value}\n")),
                None => Reply::fail(1, ""),
            },
            Call::ConfigSet => Reply {
                set: Some((operands[0].to_owned(), operands[1].to_owned())),
                ..Reply::ok(Vec::new())
            },
            Call::Launcher => launcher::answer(&self.launchers, operands[0]),
            Call::Stopped(call) => stopped::answer(call, &operands, repository),
            Call::Base(call) => base::answer(call, &operands, repository, input),
            Call::Yard(call) => yard::answer(call, &operands, repository, &yard::directory(args)),
            Call::Index(call) => index::answer(call, &operands, repository),
            Call::Head(call) => head::answer(call, &operands, repository),
            Call::Branch(call) => branch::answer(call, &operands, repository),
        }
    }
}

impl Repository {
    /// The porcelain v1 `-z` records of the entries under `pathspecs`: tracked changes first,
    /// then untracked files, each group sorted by path, as git writes them.
    fn porcelain(&self, pathspecs: &[&str]) -> Vec<u8> {
        let scopes: Vec<String> = pathspecs
            .iter()
            .map(|pathspec| scope(&self.prefix, pathspec))
            .collect();
        let mut entries: Vec<&Entry> = self
            .status
            .iter()
            .filter(|entry| scopes.iter().any(|scope| within(&entry.path, scope)))
            .collect();
        entries.sort_by_key(|entry| (entry.code == "??", entry.path.as_str()));
        let mut out = Vec::new();
        for entry in entries {
            out.extend_from_slice(format!("{} {}\0", entry.code, entry.path).as_bytes());
            if let Some(from) = &entry.from {
                out.extend_from_slice(format!("{from}\0").as_bytes());
            }
        }
        out
    }
}

/// What a `--name-only -z` listing of `paths` prints: each path once, sorted, ended by a NUL.
fn nul_ended(mut paths: Vec<&str>) -> Reply {
    paths.sort_unstable();
    paths.dedup();
    let mut out = Vec::new();
    for path in paths {
        out.extend_from_slice(path.as_bytes());
        out.push(0);
    }
    Reply::ok(out)
}

/// A pathspec relative to the working directory, as a path from the top level.
fn scope(prefix: &str, pathspec: &str) -> String {
    let pathspec = pathspec.trim_end_matches('/');
    if pathspec == "." {
        prefix.trim_end_matches('/').to_owned()
    } else {
        format!("{prefix}{pathspec}")
    }
}

fn within(path: &str, scope: &str) -> bool {
    scope.is_empty()
        || path == scope
        || path
            .strip_prefix(scope)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The call the arguments make and its operands (the pathspecs of a status, the name and value
/// of a configuration call), after any leading `-C <directory>` pairs, or `None` for a call the
/// simulator does not answer.
fn parse(args: &[String]) -> Option<(Call, Vec<&str>)> {
    let mut rest: Vec<&str> = args.iter().map(String::as_str).collect();
    while rest.first() == Some(&"-C") && rest.len() >= 2 {
        rest.drain(..2);
    }
    match rest.as_slice() {
        ["rev-parse", "--show-prefix"] => Some((Call::ShowPrefix, Vec::new())),
        ["symbolic-ref", "--quiet", "--short", "HEAD"] => Some((Call::CurrentBranch, Vec::new())),
        [
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            pathspecs @ ..,
        ] if !pathspecs.is_empty() => Some((Call::Status, pathspecs.to_vec())),
        ["config", "--local", "--get", name] => Some((Call::ConfigGet, vec![*name])),
        ["config", "--local", name, value] if !name.starts_with('-') => {
            Some((Call::ConfigSet, vec![*name, *value]))
        }
        rest => launcher::parse(rest)
            .map(|command| (Call::Launcher, vec![command]))
            .or_else(|| {
                stopped::parse(rest).map(|(call, operands)| (Call::Stopped(call), operands))
            })
            .or_else(|| base::parse(rest).map(|(call, operands)| (Call::Base(call), operands)))
            .or_else(|| yard::parse(rest).map(|(call, operands)| (Call::Yard(call), operands)))
            .or_else(|| index::parse(rest).map(|(call, operands)| (Call::Index(call), operands)))
            .or_else(|| head::parse(rest).map(|(call, operands)| (Call::Head(call), operands)))
            .or_else(|| branch::parse(rest).map(|(call, operands)| (Call::Branch(call), operands))),
    }
}
