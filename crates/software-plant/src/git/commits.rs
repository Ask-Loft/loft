//! The commits a scenario gives the git simulator's calls of Yard Client: the parents of each, when
//! it was made, the paths it changed and the change it makes, the commit at a revision's tip and
//! those a branch's tip once was, and the one that brought a text into a path.

use super::GitScenario;

impl GitScenario {
    /// The same repository, holding the commit `commit` whose parents are `parents`, the first one
    /// first: none for the first commit, and two for a merge commit.
    #[must_use]
    pub fn descending(mut self, commit: &str, parents: &[&str]) -> Self {
        self.repository_mut().yard.ancestry.parents.insert(
            commit.to_owned(),
            parents.iter().map(|&parent| parent.to_owned()).collect(),
        );
        self
    }

    /// The same repository, in which `commit` was made at `at` seconds and changed each of `paths`
    /// from what its first parent held.
    #[must_use]
    pub fn changing(mut self, commit: &str, at: u64, paths: &[&str]) -> Self {
        let ancestry = &mut self.repository_mut().yard.ancestry;
        ancestry.times.insert(commit.to_owned(), at);
        for path in paths {
            let commits = ancestry.changed.entry((*path).to_owned()).or_default();
            commits.insert(commit.to_owned());
        }
        self
    }

    /// The same repository, in which the tip of `revision`, such as a local branch the scenario
    /// holds, is `commit`. The branch checked out is asked for by its name.
    #[must_use]
    pub fn at_tip(mut self, revision: &str, commit: &str) -> Self {
        self.repository_mut()
            .yard
            .ancestry
            .tips
            .insert(revision.to_owned(), commit.to_owned());
        self
    }

    /// The same repository, in which each of `commits`, newest first, was at the tip of the local
    /// branch `branch`, as its reflog tells.
    #[must_use]
    pub fn once_at(mut self, branch: &str, commits: &[&str]) -> Self {
        self.repository_mut().yard.ancestry.past_tips.insert(
            branch.to_owned(),
            commits.iter().map(|&commit| commit.to_owned()).collect(),
        );
        self
    }

    /// The same repository, in which `commit` makes the change `patch`: any text, the same for two
    /// commits that make the same change, as a rebase makes them.
    #[must_use]
    pub fn patching(mut self, commit: &str, patch: &str) -> Self {
        let patches = &mut self.repository_mut().yard.ancestry.patches;
        patches.insert(commit.to_owned(), patch.to_owned());
        self
    }

    /// The same repository, in which the latest commit of `branch`'s first-parent chain that brought
    /// `text` into `path` is `commit`, its id and the time in seconds it was committed, as a merge
    /// brings what its first parent lacked. A log of `HEAD` asks of the branch checked out, and
    /// asks for a commit checked out, as `committed` scripts it.
    #[must_use]
    pub fn bringing(self, branch: &str, path: &str, text: &str, commit: (&str, u64)) -> Self {
        let (id, at) = commit;
        let mut brought = self.changing(id, at, &[path]);
        brought
            .repository_mut()
            .yard
            .brought
            .insert(format!("{branch}:{path}:{text}"), (id.to_owned(), at));
        brought
    }
}
