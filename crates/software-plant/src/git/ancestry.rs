//! The calls with which Yard Client learns whose commits came to a branch, as the git simulator
//! answers them from the commits and the tips a scenario gives: the commits of a revision's
//! first-parent chain that another does not reach, those of them that changed a path, the newest
//! commit that two revisions both reach, the commits a local branch's tip once was, and how many
//! commits of a revision make a change another lacks.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Reply;
use super::base::not_an_object;

/// The calls that read how commits descend from each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AncestryCall {
    /// `git rev-list --first-parent --parents --timestamp <revision>..<revision> --`
    Chain,
    /// `git rev-list --first-parent <revision>..<revision> -- <path>`
    Changed,
    /// `git merge-base <revision> <revision>`, the first of them other than `HEAD`, whose call the
    /// base commit's scenario answers
    CommonCommit,
    /// `git rev-list -g refs/heads/<branch> --`
    PastTips,
    /// `git rev-list --count --cherry-pick --right-only --no-merges <revision>...<revision> --`
    Unmatched,
}

/// How the commits of a repository descend from each other, as far as a test gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ancestry {
    /// The parents of each commit, the first one first, by the commit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parents: BTreeMap<String, Vec<String>>,
    /// The time each commit was made at, in seconds, by the commit; 0 for one it does not give.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub times: BTreeMap<String, u64>,
    /// The commits that changed a path from what their first parent held, by the path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub changed: BTreeMap<String, BTreeSet<String>>,
    /// The commit at the tip of each branch or other revision, by its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tips: BTreeMap<String, String>,
    /// The commits that were at the tip of each local branch, newest first, by the branch, as its
    /// reflog tells them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub past_tips: BTreeMap<String, Vec<String>>,
    /// The change each commit makes, by the commit: any text, the same for two commits that make the
    /// same change. One it does not give makes a change of its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub patches: BTreeMap<String, String>,
}

impl Ancestry {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Whether the scenario gives `revision` a tip, or gives it as a commit, were it only as the
    /// parent of another.
    pub(super) fn knows(&self, revision: &str) -> bool {
        let mut parents = self.parents.values().flatten();
        self.tips.contains_key(revision)
            || self.parents.contains_key(revision)
            || parents.any(|parent| parent == revision)
    }

    /// The commit `revision` names: the tip of a branch, or a commit itself.
    fn commit<'a>(&'a self, revision: &'a str) -> &'a str {
        self.tips.get(revision).map_or(revision, String::as_str)
    }

    pub(super) fn parents(&self, commit: &str) -> &[String] {
        self.parents.get(commit).map_or(&[], Vec::as_slice)
    }

    /// Whether `commit` changed `path` from what its first parent held.
    fn changes(&self, commit: &str, path: &str) -> bool {
        (self.changed.get(path)).is_some_and(|commits| commits.contains(commit))
    }

    /// Each commit of `revision`'s first-parent chain that `other` does not reach, newest first;
    /// none for a revision whose commit the scenario does not give.
    fn chain<'a>(&'a self, other: &'a str, revision: &'a str) -> Vec<&'a str> {
        let reached = self.reached(self.commit(other));
        let tip = self.knows(revision).then(|| self.commit(revision));
        std::iter::successors(tip, |commit| {
            self.parents(commit).first().map(String::as_str)
        })
        .take_while(|commit| !reached.contains(commit))
        .collect()
    }

    /// Every commit that `commit` reaches, itself included.
    fn reached<'a>(&'a self, commit: &'a str) -> BTreeSet<&'a str> {
        let mut reached = BTreeSet::new();
        let mut pending = vec![commit];
        while let Some(commit) = pending.pop() {
            if reached.insert(commit) {
                pending.extend(self.parents(commit).iter().map(String::as_str));
            }
        }
        reached
    }

    /// How many commits, merges aside, `revision` reaches and `other` does not, less each that makes
    /// the same change as one that `other` alone reaches; none for a revision whose commit the
    /// scenario does not give.
    fn unmatched(&self, other: &str, revision: &str) -> usize {
        if !self.knows(revision) {
            return 0;
        }
        let [theirs, ours] = [other, revision].map(|each| self.reached(self.commit(each)));
        let is_merge = |commit: &str| self.parents(commit).len() > 1;
        let patch = |commit: &str| self.patches.get(commit);
        let made: BTreeSet<&String> = (theirs.difference(&ours))
            .filter(|commit| !is_merge(commit))
            .filter_map(|commit| patch(commit))
            .collect();
        let is_matched = |commit: &str| patch(commit).is_some_and(|same| made.contains(same));
        let own = ours.difference(&theirs);
        own.filter(|commit| !is_merge(commit) && !is_matched(commit))
            .count()
    }

    /// Each commit that was at the tip of the local branch `branch`, newest first, one per line.
    fn past_tips_of(&self, branch: &str) -> String {
        let tips = self.past_tips.get(branch).into_iter().flatten();
        tips.flat_map(|tip| [tip.as_str(), "\n"]).collect()
    }
}

/// The path from the top of the worktree that a pathspec opened by `:/` names, as Yard Client gives
/// every one, whichever directory the call runs in; none for any other, which the simulator does
/// not answer.
pub(super) fn from_top(pathspec: &str) -> Option<&str> {
    pathspec.strip_prefix(":/")
}

/// The call the arguments make and its operands, after any `-C` pairs were taken off.
pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(AncestryCall, Vec<&'a str>)> {
    match rest {
        [
            "rev-list",
            "--first-parent",
            "--parents",
            "--timestamp",
            range,
            "--",
        ] => {
            let (other, revision) = range.split_once("..")?;
            Some((AncestryCall::Chain, vec![other, revision]))
        }
        ["rev-list", "--first-parent", range, "--", path] => {
            let (other, revision) = range.split_once("..")?;
            Some((
                AncestryCall::Changed,
                vec![other, revision, from_top(path)?],
            ))
        }
        ["merge-base", one, other]
            if *one != "HEAD" && !one.starts_with('-') && !other.starts_with('-') =>
        {
            Some((AncestryCall::CommonCommit, vec![one, other]))
        }
        ["rev-list", "-g", reference, "--"] if reference.starts_with("refs/heads/") => {
            Some((AncestryCall::PastTips, vec![*reference]))
        }
        [
            "rev-list",
            "--count",
            "--cherry-pick",
            "--right-only",
            "--no-merges",
            range,
            "--",
        ] => {
            let (other, revision) = range.split_once("...")?;
            Some((AncestryCall::Unmatched, vec![other, revision]))
        }
        _ => None,
    }
}

/// Answers a call from `ancestry`, where `named` gives the name a scenario scripts a revision
/// under, or none for a revision that names no commit.
pub(super) fn answer<'a>(
    call: AncestryCall,
    operands: &[&'a str],
    ancestry: &Ancestry,
    named: impl Fn(&'a str) -> Option<&'a str>,
) -> Reply {
    if call == AncestryCall::PastTips {
        return match named(operands[0]) {
            Some(branch) => Reply::ok(ancestry.past_tips_of(branch)),
            None => Reply::fail(128, format!("fatal: bad revision '{}'\n", operands[0])),
        };
    }
    let (one, other) = (operands[0], operands[1]);
    let Some((from, to)) = named(one).zip(named(other)) else {
        return unknown(call, one, other, named);
    };
    let lines: String = match call {
        AncestryCall::CommonCommit => return common_commit(ancestry, from, to),
        AncestryCall::Chain => (ancestry.chain(from, to).into_iter())
            .map(|commit| dated(ancestry, commit))
            .collect(),
        AncestryCall::Changed => (ancestry.chain(from, to).into_iter())
            .filter(|commit| ancestry.changes(commit, operands[2]))
            .flat_map(|commit| [commit, "\n"])
            .collect(),
        AncestryCall::Unmatched => format!("{}\n", ancestry.unmatched(from, to)),
        AncestryCall::PastTips => ancestry.past_tips_of(from),
    };
    Reply::ok(lines)
}

/// What git answers to a call of two revisions, `one` and `other`, either of which names no commit
/// the scenario gives, where `named` gives the name a scenario scripts a revision under. A range
/// whose ends both name a commit or are full commit ids is invalid, and any other names a bad
/// revision; `merge-base` tells of the first of its revisions that names no commit.
fn unknown<'a>(
    call: AncestryCall,
    one: &'a str,
    other: &'a str,
    named: impl Fn(&'a str) -> Option<&'a str>,
) -> Reply {
    let ids_alone = [one, other]
        .into_iter()
        .all(|end| named(end).is_some() || full_id(end));
    let message = match call {
        AncestryCall::CommonCommit => {
            let unknown = if named(one).is_none() { one } else { other };
            if !full_id(unknown) {
                return not_an_object(unknown);
            }
            format!("fatal: Not a valid commit name {unknown}\n")
        }
        AncestryCall::Unmatched if ids_alone => {
            format!("fatal: Invalid symmetric difference expression {one}...{other}\n")
        }
        AncestryCall::Unmatched => format!("fatal: bad revision '{one}...{other}'\n"),
        _ if ids_alone => format!("fatal: Invalid revision range {one}..{other}\n"),
        _ => format!("fatal: bad revision '{one}..{other}'\n"),
    };
    Reply::fail(128, message)
}

/// Whether git reads `revision` as a full commit id, 40 hexadecimal digits in either case, which it
/// looks up as an object and never as a name; for one it does not hold, it answers with its
/// messages for an object it lacks rather than for a name that names nothing.
pub(super) fn full_id(revision: &str) -> bool {
    revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The line `rev-list --parents --timestamp` prints of `commit`: the time it was made at, its id
/// and its parents, separated by spaces.
fn dated(ancestry: &Ancestry, commit: &str) -> String {
    let at = ancestry.times.get(commit).copied().unwrap_or_default();
    let mut words = vec![at.to_string(), commit.to_owned()];
    words.extend_from_slice(ancestry.parents(commit));
    words.join(" ") + "\n"
}

/// What `merge-base <one> <other>` prints: the newest commit both reach, the one of those that
/// reaches every other, on a line; nothing, exiting 1, where they share none, as for a revision
/// whose commit the scenario does not give. A history that crossed merges, where no common commit
/// reaches every other, is more than a scenario can ask of it.
fn common_commit(ancestry: &Ancestry, one: &str, other: &str) -> Reply {
    if !ancestry.knows(one) || !ancestry.knows(other) {
        return Reply::fail(1, "");
    }
    let [one, other] = [one, other].map(|revision| ancestry.reached(ancestry.commit(revision)));
    let newest = (one.intersection(&other)).max_by_key(|commit| ancestry.reached(commit).len());
    match newest {
        Some(commit) => Reply::ok(format!("{commit}\n")),
        None => Reply::fail(1, ""),
    }
}
