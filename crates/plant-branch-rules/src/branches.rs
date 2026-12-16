//! The branches a history brings: the line of first parents from `HEAD`, and each line that a
//! merge on a line already read brings from its other parents, back to a commit of a line read
//! before it or out of the history.

use std::collections::HashMap;

use crate::commit::Commit;

/// The branches of `commits`, each after its parents and `HEAD` last: each branch the places of
/// its commits, oldest first, the line from `HEAD` first. A line's merges bring their branches
/// oldest first, each followed by the branches its own merges bring, so that a branch cut from
/// another that merged before it, directly or through another merge, ends where that one begins.
pub(crate) fn branches(commits: &[Commit]) -> Vec<Vec<usize>> {
    let place: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(at, commit)| (commit.id.as_str(), at))
        .collect();
    let within = |id: &String| place.get(id.as_str()).copied();
    let mut read = vec![false; commits.len()];
    // A stack, so that a branch a merge brings is read, with each branch that its own merges
    // bring, before the branches that later merges bring.
    let mut tips: Vec<usize> = commits.len().checked_sub(1).into_iter().collect();
    let mut found = Vec::new();
    while let Some(tip) = tips.pop() {
        let mut line = Vec::new();
        let mut merged = Vec::new();
        let mut at = Some(tip);
        while let Some(here) = at.filter(|here| !read[*here]) {
            read[here] = true;
            line.push(here);
            let parents = &commits[here].parents;
            merged.extend(parents.iter().skip(1).filter_map(within));
            at = parents.first().and_then(within);
        }
        tips.extend(merged);
        line.reverse();
        if !line.is_empty() {
            found.push(line);
        }
    }
    found
}
