//! The calls with which Yard Client learns whose commits a merge commit brought in, as the git
//! simulator answers them from the commits and the tips a scenario gives: a commit's second
//! parent, and the commits of a revision's first-parent chain that another does not reach.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Reply;

/// The calls that read how commits descend from each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AncestryCall {
    /// `git rev-parse -q --verify <commit>^2`
    SecondParent,
    /// `git rev-list --first-parent --parents <revision>..<revision> --`
    Chain,
}

/// How the commits of a repository descend from each other, as far as a test gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ancestry {
    /// The parents of each commit, the first one first, by the commit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parents: BTreeMap<String, Vec<String>>,
    /// The commit at the tip of each branch or other revision, by its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tips: BTreeMap<String, String>,
}

impl Ancestry {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Whether the scenario gives `revision` a tip, or gives it as a commit.
    pub(super) fn knows(&self, revision: &str) -> bool {
        self.tips.contains_key(revision) || self.parents.contains_key(revision)
    }

    /// The commit `revision` names: the tip of a branch, or a commit itself.
    fn commit<'a>(&'a self, revision: &'a str) -> &'a str {
        self.tips.get(revision).map_or(revision, String::as_str)
    }

    fn parents(&self, commit: &str) -> &[String] {
        self.parents.get(commit).map_or(&[], Vec::as_slice)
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
}

/// The call the arguments make and its operands, after any `-C` pairs were taken off.
pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(AncestryCall, Vec<&'a str>)> {
    match rest {
        ["rev-parse", "-q", "--verify", revision] => {
            let commit = revision.strip_suffix("^2")?;
            Some((AncestryCall::SecondParent, vec![commit]))
        }
        ["rev-list", "--first-parent", "--parents", range, "--"] => {
            let (other, revision) = range.split_once("..")?;
            Some((AncestryCall::Chain, vec![other, revision]))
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
    match call {
        AncestryCall::SecondParent => match ancestry.parents(operands[0]).get(1) {
            Some(parent) => Reply::ok(format!("{parent}\n")),
            None => Reply::fail(1, ""),
        },
        AncestryCall::Chain => {
            let (other, revision) = (operands[0], operands[1]);
            match named(other).zip(named(revision)) {
                Some((other, revision)) => chain(ancestry, other, revision),
                None => Reply::fail(128, format!("fatal: bad revision '{other}..{revision}'\n")),
            }
        }
    }
}

/// What `rev-list --first-parent --parents <other>..<revision> --` prints: each commit of
/// `revision`'s first-parent chain that `other` does not reach, newest first, each on a line before
/// its parents; nothing for a revision whose commit the scenario does not give.
fn chain(ancestry: &Ancestry, other: &str, revision: &str) -> Reply {
    let reached = ancestry.reached(ancestry.commit(other));
    let mut out = String::new();
    let mut next = (ancestry.knows(revision)).then(|| ancestry.commit(revision));
    while let Some(commit) = next.filter(|commit| !reached.contains(commit)) {
        let parents = ancestry.parents(commit);
        out.push_str(commit);
        for parent in parents {
            out.push(' ');
            out.push_str(parent);
        }
        out.push('\n');
        next = parents.first().map(String::as_str);
    }
    Reply::ok(out)
}
