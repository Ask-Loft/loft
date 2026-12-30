//! The git runner: every call Loft makes of git runs `git -C <directory> <call>` through it,
//! with git's optional locks off, so that reading a repository never takes the index lock (the
//! accepted decision "Git is an external component reached through the `git` command"). Tests
//! give it the Software Plant's simulator in place of git.

use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

use crate::PortError;

/// What git prints, with exit code 128, in a directory outside any repository.
pub const NOT_A_REPOSITORY: &str = "not a git repository";
/// The checked-out branch; exit 1 on a detached HEAD.
pub const CURRENT_BRANCH: [&str; 4] = ["symbolic-ref", "--quiet", "--short", "HEAD"];
/// A path under the worktree's own git directory, from the working directory, completed by it.
pub const GIT_PATH: [&str; 2] = ["rev-parse", "--git-path"];
/// The top of the worktree, as an absolute path.
pub const TOP_LEVEL: [&str; 2] = ["rev-parse", "--show-toplevel"];
/// The commit where HEAD left a revision, completed by the revision.
pub const MERGE_BASE: [&str; 2] = ["merge-base", "HEAD"];
/// The paths a commit changes against its first parent, or holds where it has none, from the
/// top level, each ended by a NUL; completed by the commit.
pub const COMMIT_FILES: [&str; 7] = [
    "diff-tree",
    "--root",
    "--no-commit-id",
    "--name-only",
    "--no-renames",
    "-r",
    "-z",
];

/// What `git merge-base HEAD <revision>` says of a revision that names a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeBase {
    /// The commit where HEAD left the revision.
    Commit(String),
    /// HEAD and the revision share no history.
    Unrelated,
}

/// Runs git.
pub struct Git {
    command: Box<dyn Fn() -> Command>,
}

impl Default for Git {
    /// Runs the `git` on the search path.
    fn default() -> Self {
        Self::from_command(|| Command::new("git"))
    }
}

impl Git {
    /// Runs the git command that `command` starts, with the arguments of each call added.
    pub fn from_command(command: impl Fn() -> Command + 'static) -> Self {
        Self {
            command: Box::new(command),
        }
    }

    /// The command of one call in `dir`: with git's optional locks off, and in the C locale, as
    /// the messages the port reads are git's own words, which another locale translates.
    fn call(&self, dir: &Path, call: &[&str]) -> Command {
        let mut command = (self.command)();
        command
            .arg("-C")
            .arg(dir)
            .args(call)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C");
        command
    }

    /// Runs one call in `dir`, and gives what it printed and how it exited.
    ///
    /// # Errors
    ///
    /// git cannot be run.
    pub fn run(&self, dir: &Path, call: &[&str]) -> Result<Output, PortError> {
        self.call(dir, call).output().map_err(spawn_error(call))
    }

    /// Runs one call with `input` on its standard input, written from another thread so that a
    /// call that answers while it reads cannot stall on a full pipe.
    ///
    /// # Errors
    ///
    /// git cannot be run.
    pub fn run_with_input(
        &self,
        dir: &Path,
        call: &[&str],
        input: &[u8],
    ) -> Result<Output, PortError> {
        let mut child = self
            .call(dir, call)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(spawn_error(call))?;
        let mut stdin = child.stdin.take().expect("the input is piped");
        thread::scope(|scope| {
            scope.spawn(move || stdin.write_all(input));
            child.wait_with_output()
        })
        .map_err(spawn_error(call))
    }
}

fn spawn_error<'a>(call: &'a [&'a str]) -> impl FnOnce(io::Error) -> PortError + 'a {
    move |error| match error.kind() {
        io::ErrorKind::NotFound => PortError::GitUnavailable(error.to_string()),
        _ => PortError::Git {
            call: call.join(" "),
            message: error.to_string(),
        },
    }
}

/// What a call printed, where it succeeded; its call and message where it failed.
///
/// # Errors
///
/// The call exited with a code other than 0.
pub fn succeeded(call: &[&str], output: Output) -> Result<Vec<u8>, PortError> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(PortError::Git {
            call: call.join(" "),
            message: String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_owned(),
        })
    }
}

/// Whether a call that answers with its exit code alone says yes (0) or no (1).
///
/// # Errors
///
/// The call exited with another code.
pub fn yes_or_no(call: &[&str], output: Output) -> Result<bool, PortError> {
    if output.status.code() == Some(1) {
        return Ok(false);
    }
    succeeded(call, output).map(|_| true)
}

/// What a call printed, where it succeeded, and none where it exited 1, as a call that finds
/// nothing does.
///
/// # Errors
///
/// The call exited with another code than 0 or 1.
pub fn if_found(call: &[&str], output: Output) -> Result<Option<Vec<u8>>, PortError> {
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    succeeded(call, output).map(Some)
}

/// Whether a call failed because its directory lies in no repository.
#[must_use]
pub fn outside_a_repository(output: &Output) -> bool {
    output.status.code() == Some(128)
        && String::from_utf8_lossy(&output.stderr).contains(NOT_A_REPOSITORY)
}

/// The first line of a call's output.
#[must_use]
pub fn first_line(stdout: &[u8]) -> String {
    String::from_utf8_lossy(stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The commit where HEAD left `revision` in the repository that holds `dir`, or none where
/// `revision` names no commit; a revision that git would read as an option names none.
///
/// # Errors
///
/// git fails or cannot be run.
pub fn merge_base(git: &Git, dir: &Path, revision: &str) -> Result<Option<MergeBase>, PortError> {
    if revision.is_empty() || revision.starts_with('-') {
        return Ok(None);
    }
    let call: Vec<&str> = MERGE_BASE.into_iter().chain([revision]).collect();
    let output = git.run(dir, &call)?;
    match output.status.code() {
        Some(1) => return Ok(Some(MergeBase::Unrelated)),
        Some(128)
            if String::from_utf8_lossy(&output.stderr).contains("Not a valid object name") =>
        {
            return Ok(None);
        }
        _ => {}
    }
    Ok(Some(MergeBase::Commit(first_line(&succeeded(
        &call, output,
    )?))))
}

/// Why the commit where HEAD left a base cannot be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseRefusal {
    /// The directory lies outside any repository.
    NoRepository,
    /// The base names no commit.
    UnknownBase(String),
    /// The base and `HEAD` share no history.
    NoCommonAncestor(String),
    /// git failed in a way the caller does not anticipate, as the port reports it.
    Git(String),
}

impl From<PortError> for BaseRefusal {
    /// The refusal of a git that cannot run or fails, or that runs outside any repository.
    fn from(error: PortError) -> Self {
        match &error {
            PortError::Git { message, .. } if message.contains(NOT_A_REPOSITORY) => {
                Self::NoRepository
            }
            _ => Self::Git(error.to_string()),
        }
    }
}

impl fmt::Display for BaseRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRepository => f.write_str("this needs a repository; run it inside one"),
            Self::UnknownBase(base) => write!(
                f,
                "the base `{base}` names no commit; fetch it, or name another with `--base`"
            ),
            Self::NoCommonAncestor(base) => {
                write!(f, "the base `{base}` shares no history with HEAD")
            }
            Self::Git(message) => f.write_str(message),
        }
    }
}

/// The commit where HEAD left `base` in the repository that holds `dir`.
///
/// # Errors
///
/// `dir` lies outside any repository, the base names no commit or shares none with `HEAD`, or
/// git fails.
pub fn base_commit(git: &Git, dir: &Path, base: &str) -> Result<String, BaseRefusal> {
    match merge_base(git, dir, base)? {
        Some(MergeBase::Commit(commit)) => Ok(commit),
        Some(MergeBase::Unrelated) => Err(BaseRefusal::NoCommonAncestor(base.to_owned())),
        None => Err(BaseRefusal::UnknownBase(base.to_owned())),
    }
}

/// The NUL-ended records of a call's output, such as the paths of a `--name-only -z` listing.
pub fn records(stdout: &[u8]) -> impl Iterator<Item = String> + '_ {
    stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| String::from_utf8_lossy(record).into_owned())
}

impl Git {
    /// Reads stdout for a background query, draining the pipe while waiting for git.
    ///
    /// # Errors
    ///
    /// Returns a timeout after stopping and reaping an overdue child, or an I/O error
    /// if the query fails. Discards incomplete answers.
    pub fn bounded(
        &self,
        dir: &Path,
        call: &[&str],
        budget: std::time::Duration,
    ) -> io::Result<Vec<u8>> {
        use crate::clock::SystemClock;

        let clock = SystemClock::from_env();
        let mut child = self
            .call(dir, call)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        bounded_output(&mut child, &clock, budget)
    }
}

fn bounded_output(
    child: &mut std::process::Child,
    clock: &impl crate::clock::Clock,
    budget: std::time::Duration,
) -> io::Result<Vec<u8>> {
    let mut stdout = child.stdout.take().expect("piped stdout");
    let reader = thread::Builder::new().spawn(move || {
        use std::io::Read as _;
        let mut out = Vec::new();
        stdout.read_to_end(&mut out)?;
        Ok(out)
    });
    let result = reader.and_then(|reader| collect(child, reader, clock, budget));

    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn collect(
    child: &mut std::process::Child,
    reader: thread::JoinHandle<io::Result<Vec<u8>>>,
    clock: &impl crate::clock::Clock,
    budget: std::time::Duration,
) -> io::Result<Vec<u8>> {
    use std::time::Duration;
    loop {
        let left = budget.saturating_sub(clock.elapsed());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(io::Error::other("git failed"));
            }
            if reader.is_finished() {
                return reader
                    .join()
                    .map_err(|_| io::Error::other("reading git output failed"))?;
            }
        }
        clock.wait(left.min(Duration::from_millis(5)));
    }
}

#[cfg(test)]
#[test]
fn an_overdue_git_waiting_for_input_is_stopped_and_reaped_before_returning() {
    use crate::clock::SystemClock;
    use software_plant::GitScenario;
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("loft-git-budget-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plant = GitScenario::clean_on("main").install(&dir);
    let mut child = plant
        .git()
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The simulator cannot finish its batch until it sees EOF. Keep the writer open.
    let input = child.stdin.take().unwrap();
    let result = bounded_output(&mut child, &SystemClock::default(), Duration::ZERO);
    let status = child.try_wait().unwrap();
    drop(input);
    let _ = child.wait();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert!(status.is_some_and(|exit| !exit.success()), "{status:?}");
}
