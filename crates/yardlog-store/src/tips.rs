//! The commit at the tip of each reference of a repository, read in one call, so that who keeps what
//! git told of a branch knows whether the branch moved since.

use std::collections::HashMap;
use std::path::Path;

use crate::YardStoreError;
use crate::git::YardGit;

/// The full name of each reference, a branch or a tag, and the id of the object it names, one per
/// line.
pub const TIPS: [&str; 2] = ["for-each-ref", "--format=%(refname) %(objectname)"];

/// Where git looks for the reference a short name stands for, first to last: before the name, and
/// after it.
const PLACES: [(&str, &str); 6] = [
    ("", ""),
    ("refs/", ""),
    ("refs/tags/", ""),
    ("refs/heads/", ""),
    ("refs/remotes/", ""),
    ("refs/remotes/", "/HEAD"),
];

/// The object each reference of a repository names, by the reference's full name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tips(HashMap<String, String>);

impl Tips {
    /// The tip of what `name` stands for, such as `develop` or `origin/develop`, found where git
    /// finds it; none where no reference has that name.
    #[must_use]
    pub fn of(&self, name: &str) -> Option<&str> {
        let mut places = PLACES.into_iter();
        places.find_map(|(before, after)| self.named(&format!("{before}{name}{after}")))
    }

    /// The tip of the local branch `branch`; none where there is none.
    #[must_use]
    pub fn of_branch(&self, branch: &str) -> Option<&str> {
        self.named(&format!("refs/heads/{branch}"))
    }

    fn named(&self, reference: &str) -> Option<&str> {
        self.0.get(reference).map(String::as_str)
    }
}

impl FromIterator<(String, String)> for Tips {
    fn from_iter<References: IntoIterator<Item = (String, String)>>(tips: References) -> Self {
        Self(tips.into_iter().collect())
    }
}

impl YardGit {
    /// The tips of the repository `dir` lies in, as they are now.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn tips(&self, dir: &Path) -> Result<Tips, YardStoreError> {
        let printed = self.printed(dir, &TIPS)?;
        let tips = printed.lines().filter_map(|line| line.split_once(' '));
        Ok(tips
            .map(|(reference, object)| (reference.to_owned(), object.to_owned()))
            .collect())
    }
}
