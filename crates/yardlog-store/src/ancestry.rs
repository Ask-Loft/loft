//! The calls with which git tells how a Yard Log reached a branch and whose commits came with it,
//! and how their answers read: the commit that brought it in, that commit's second parent, and
//! the commits of a branch's own that another revision lacks.

use yardlog::Time;

/// The id and the committer time, in seconds, of the latest commit of a revision's first-parent
/// chain that brought a text into a path, completed by `-S` with the text, the revision, `--` and
/// the path; a merge counts as bringing what its first parent lacked. Exit 128 on `HEAD` before the
/// first commit. No setting of git's log changes the answer: `-m` reads a merge against its
/// parents, in the way `log.diffMerges` says and in a git whose `--first-parent` does not imply
/// it; `--root` reads the first commit whatever `log.showRoot` says; `--no-follow` keeps
/// `log.follow` from another branch's Yard Log that the path is a copy of; `--no-show-signature`
/// keeps the check of a signature out of the line; and `--no-textconv` searches the file itself.
pub const BROUGHT: [&str; 12] = [
    "-c",
    "log.diffMerges=separate",
    "log",
    "-1",
    "--first-parent",
    "-m",
    "--root",
    "--no-follow",
    "--no-show-signature",
    "--no-textconv",
    "--diff-filter=AM",
    "--format=%H %ct",
];
/// The object a revision names, completed by it; exit 1, with no message, where it names none.
pub const VERIFY: [&str; 3] = ["rev-parse", "-q", "--verify"];
/// What completes a commit given to [`VERIFY`] to name its second parent, which only a merge commit
/// has: the commit it merged.
pub const SECOND_PARENT: &str = "^2";
/// Each commit of a revision's first-parent chain that another does not reach, newest first, one
/// per line before its parents, completed by `<another>..<revision>` and `--`; nothing where the
/// other reaches the revision, and exit 128, `bad revision`, where either names no commit.
pub const CHAIN: [&str; 3] = ["rev-list", "--first-parent", "--parents"];

/// The commit that brought Yard Log to a branch, and when it was committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub commit: String,
    pub at: Time,
}

/// The commit and time the line of [`BROUGHT`] prints, its id and its committer time in seconds
/// apart by a space; none where it is not that.
pub(crate) fn arrival(line: &str) -> Option<Arrival> {
    let (commit, seconds) = line.split_once(' ')?;
    let at = Time::from_unix_seconds(seconds.parse().ok()?).ok()?;
    let is_id = !commit.is_empty() && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_id.then(|| Arrival {
        commit: commit.to_owned(),
        at,
    })
}

/// The commit that the commits of `chain`, as [`CHAIN`] prints them, go on from: the first parent
/// of the oldest of them, and so the latest of the same chain that the other revision holds; none
/// where the oldest is a first commit.
pub(crate) fn goes_on_from(chain: &str) -> Option<&str> {
    chain.lines().next_back()?.split(' ').nth(1)
}

/// Whether a commit of `chain`, as [`CHAIN`] prints them, is a merge commit that merged `commit`,
/// its second parent.
pub(crate) fn merged(chain: &str, commit: &str) -> bool {
    let second_parent = |line: &str| line.split(' ').nth(2) == Some(commit);
    chain.lines().any(second_parent)
}
