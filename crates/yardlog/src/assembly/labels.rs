//! An Assembly's labels (the Feature "Label a shipped Assembly"): what its labels file holds, the
//! labels a publish gives shipped Assemblies, and two copies of one labels file joined (the
//! Feature "Merge two copies of Yard Log"). The file lies beside the Assembly's root and holds its
//! key and its label, `A-<n>`, with each node of its approved spec diff and the label that node
//! holds after the publish; no write of Yard Log changes it. A publish numbers the Assemblies it
//! labels after the highest label that any labels file in the tree holds, in the order in which
//! they reached the publish branch; two copies of a labels file join only where they agree.

use std::fmt;

use crate::actor::act::Time;
use crate::record::keys::{Key, YardLogKey};

/// An Assembly's label, `A-<n>`, numbered from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssemblyLabel(u64);

impl AssemblyLabel {
    /// The label numbered `number`; none for 0.
    #[must_use]
    pub const fn new(number: u64) -> Option<Self> {
        if number == 0 {
            None
        } else {
            Some(Self(number))
        }
    }

    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }

    /// Reads `A-<n>`, with no leading zero.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix("A-")?;
        let canonical = !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && !digits.starts_with('0');
        if canonical {
            digits.parse().ok().and_then(Self::new)
        } else {
            None
        }
    }
}

impl fmt::Display for AssemblyLabel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "A-{}", self.0)
    }
}

/// One node of the approved spec diff, by its key, with the label it holds after the publish, or
/// last held where the spec diff removed it; none for a node that never held one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bound {
    pub node: Key,
    pub label: Option<String>,
}

/// An Assembly's labels file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub assembly: YardLogKey,
    pub label: AssemblyLabel,
    /// In the order of their keys, each key once.
    pub nodes: Vec<Bound>,
}

impl Labels {
    /// The labels of `assembly`, with `nodes` put in the order of their keys.
    #[must_use]
    pub fn new(assembly: YardLogKey, label: AssemblyLabel, mut nodes: Vec<Bound>) -> Self {
        nodes.sort();
        nodes.dedup_by(|a, b| a.node == b.node);
        Self {
            assembly,
            label,
            nodes,
        }
    }
}

/// A shipped Assembly that holds no label yet, with when it reached the publish branch: its
/// recorded merge, or else the commit that first brought its Yard Log to the branch; none where
/// neither is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unlabeled {
    pub key: YardLogKey,
    pub reached: Option<Time>,
}

/// The label each of `unlabeled` takes, given the labels the tree's labels files hold: the next
/// number after the highest of them, from 1, in the order each reached the publish branch, one
/// whose time is unknown after the rest, and by key where two reached it at one time.
#[must_use]
pub fn allocate(
    held: impl IntoIterator<Item = AssemblyLabel>,
    mut unlabeled: Vec<Unlabeled>,
) -> Vec<(YardLogKey, AssemblyLabel)> {
    let highest = held.into_iter().map(AssemblyLabel::number).max();
    unlabeled.sort_by_key(|assembly| (assembly.reached.is_none(), assembly.reached, assembly.key));
    let first = highest.unwrap_or_default();
    unlabeled
        .into_iter()
        .zip(1..)
        .filter_map(|(assembly, step)| {
            let label = AssemblyLabel::new(first.checked_add(step)?)?;
            Some((assembly.key, label))
        })
        .collect()
}

/// Two copies of one Assembly's labels file joined: each node either copy binds, once.
///
/// # Errors
///
/// The copies name two Assemblies, give the Assembly two labels, or give one node two labels;
/// the message says which.
pub fn join(ours: &Labels, theirs: &Labels) -> Result<Labels, String> {
    if ours.assembly != theirs.assembly {
        return Err(format!(
            "the copies label two Assemblies, {} and {}",
            ours.assembly, theirs.assembly
        ));
    }
    if ours.label != theirs.label {
        return Err(format!(
            "the copies give the Assembly two labels, {} and {}",
            ours.label, theirs.label
        ));
    }
    let mut nodes = ours.nodes.clone();
    for bound in &theirs.nodes {
        match nodes.iter().find(|held| held.node == bound.node) {
            Some(held) if held.label != bound.label => {
                let named = |label: &Option<String>| label.clone().unwrap_or_else(|| "none".into());
                return Err(format!(
                    "the copies give the node {} two labels, {} and {}",
                    bound.node,
                    named(&held.label),
                    named(&bound.label)
                ));
            }
            Some(_) => {}
            None => nodes.push(bound.clone()),
        }
    }
    Ok(Labels::new(ours.assembly, ours.label, nodes))
}
