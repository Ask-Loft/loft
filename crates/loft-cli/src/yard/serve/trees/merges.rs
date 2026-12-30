//! Whether each Assembly's base branch holds its Yard Log, kept from one listing to the next: git is
//! asked it in several calls, and a repository's trees keep the Yard Logs of all its past
//! Assemblies. The answer is the same in every tree of the repository, and changes only as the base
//! branch or the Assembly's own branch moves, or the latter is deleted, so it is kept with the
//! commits at their tips, which one call gives for the whole repository.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use yardlog::record::keys::YardLogKey;
use yardlog_store::Place;
use yardlog_store::tips::Tips;

/// What git is asked: whether the branch `base` of a repository, told by its common directory,
/// holds the Yard Log of `branch` whose key is `key`, by a merge of that branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Asked {
    common_dir: PathBuf,
    branch: String,
    base: String,
    key: YardLogKey,
}

impl Asked {
    /// What is asked of the Yard Log of `branch` that `place`'s tree holds.
    pub fn of(place: &Place, branch: &str, base: &str, key: YardLogKey) -> Self {
        Self {
            common_dir: place.common_dir.clone(),
            branch: branch.to_owned(),
            base: base.to_owned(),
            key,
        }
    }
}

/// The commits an answer was given at: the tip of the base branch, and that of the Assembly's own
/// branch, where there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stood {
    base: String,
    own: Option<String>,
}

/// What git answered to each question, with the tips it answered at.
type Answers = HashMap<Asked, (Stood, bool)>;

/// What git last answered.
#[derive(Default)]
pub struct Merges(Mutex<Answers>);

impl Merges {
    /// The answers kept, whichever thread held them last, as a thread that panicked left them.
    fn answers(&self) -> MutexGuard<'_, Answers> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One listing's questions, before the first.
    pub fn listing(&self) -> Listing<'_> {
        Listing {
            merges: self,
            tips: HashMap::new(),
            given: HashMap::new(),
        }
    }

    /// The answer kept to `asked`, where it was given at `stood`.
    fn kept(&self, asked: &Asked, stood: &Stood) -> Option<bool> {
        let answers = self.answers();
        let (at, holds) = answers.get(asked)?;
        (at == stood).then_some(*holds)
    }
}

/// The questions of one listing, which reads the tips of each repository once and gives each
/// question one answer.
pub struct Listing<'a> {
    merges: &'a Merges,
    /// The tips of each repository asked of, by its common directory; none where git failed.
    tips: HashMap<PathBuf, Option<Tips>>,
    given: HashMap<Asked, bool>,
}

impl Listing<'_> {
    /// The answer to `asked`: this listing's own, or the one kept while neither tip moved, or what
    /// `ask` learns from git. `tips` reads the repository's. An answer git failed to give is no and
    /// is not kept; neither is one of a base branch that no reference names, whose moves the tips do
    /// not show.
    pub fn holds(
        &mut self,
        asked: Asked,
        tips: impl FnOnce() -> Option<Tips>,
        ask: impl FnOnce() -> Option<bool>,
    ) -> bool {
        if let Some(given) = self.given.get(&asked) {
            return *given;
        }
        let stood = self.stood(&asked, tips);
        let kept = (stood.as_ref()).and_then(|stood| self.merges.kept(&asked, stood));
        let holds = kept.unwrap_or_else(|| {
            let told = ask();
            if let Some(answer) = stood.zip(told) {
                self.merges.answers().insert(asked.clone(), answer);
            }
            told.unwrap_or(false)
        });
        self.given.insert(asked, holds);
        holds
    }

    /// The tips `asked` is asked at, read before git is asked, so that an answer is never kept with
    /// a tip newer than it.
    fn stood(&mut self, asked: &Asked, read: impl FnOnce() -> Option<Tips>) -> Option<Stood> {
        let tips = self.tips.entry(asked.common_dir.clone());
        let tips = tips.or_insert_with(read).as_ref()?;
        Some(Stood {
            base: tips.of(&asked.base)?.to_owned(),
            own: tips.of_branch(&asked.branch).map(str::to_owned),
        })
    }

    /// Ends the listing, and forgets the answer to each question it did not ask.
    pub fn end(self) {
        let mut answers = self.merges.answers();
        answers.retain(|asked, _| self.given.contains_key(asked));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use yardlog::record::keys::Key;

    use super::*;

    /// What is asked of the Yard Log of `feat/x`, into `base`, that the worktree at `tree` holds,
    /// one of a repository's.
    fn held_in(tree: &str, base: &str) -> Asked {
        let place = Place {
            tree: PathBuf::from(tree),
            branch: None,
            checked_out: None,
            common_dir: PathBuf::from("/work/.git"),
            git_yard: PathBuf::from(tree).join(".git/yard"),
        };
        let key = Key::parse("019a0000-0000-7000-8000-000000000001").unwrap();
        Asked::of(&place, "feat/x", base, YardLogKey::new(key))
    }

    /// The tips of a repository whose local branches stand at `branches`.
    fn tips(branches: &[(&str, &str)]) -> Tips {
        let full = |(branch, tip): &(&str, &str)| (format!("refs/heads/{branch}"), (*tip).into());
        branches.iter().map(full).collect()
    }

    /// The answers a listing gives to each of `asked` while the repository's tips are `tips` and git
    /// answers `told`, and how often it asked git.
    fn listed(
        merges: &Merges,
        asked: &[Asked],
        tips: Option<&Tips>,
        told: Option<bool>,
    ) -> (Vec<bool>, u32) {
        let (read, calls) = (Cell::new(0), Cell::new(0));
        let mut listing = merges.listing();
        let mut answer = |asked: &Asked| {
            let read_tips = || {
                read.set(read.get() + 1);
                tips.cloned()
            };
            let ask = || {
                calls.set(calls.get() + 1);
                told
            };
            listing.holds(asked.clone(), read_tips, ask)
        };
        let answers = asked.iter().map(&mut answer).collect();
        listing.end();
        assert_eq!(read.get(), 1, "the tips are read once");
        (answers, calls.get())
    }

    #[test]
    fn git_is_asked_once_for_every_tree_and_again_only_once_a_tip_it_answered_at_moves() {
        let merges = Merges::default();
        let trees = [held_in("/work", "develop"), held_in("/other", "develop")];
        let start = tips(&[("develop", "d1"), ("feat/x", "x1"), ("feat/y", "y1")]);
        let ask = |tips: &Tips, told| listed(&merges, &trees, Some(tips), Some(told));
        assert_eq!(ask(&start, false), (vec![false; 2], 1));
        assert_eq!(ask(&start, true), (vec![false; 2], 0), "nothing moved");
        let beside = tips(&[("develop", "d1"), ("feat/x", "x1"), ("feat/y", "y2")]);
        assert_eq!(ask(&beside, true), (vec![false; 2], 0), "another moved");
        let taken = tips(&[("develop", "d2"), ("feat/x", "x1")]);
        assert_eq!(ask(&taken, true), (vec![true; 2], 1), "the base moved");
        let went_on = tips(&[("develop", "d2"), ("feat/x", "x2")]);
        assert_eq!(ask(&went_on, false), (vec![false; 2], 1), "its own moved");
        let deleted = tips(&[("develop", "d2")]);
        assert_eq!(ask(&deleted, true), (vec![true; 2], 1), "its own is gone");
        assert_eq!(ask(&deleted, false), (vec![true; 2], 0), "nothing moved");
    }

    #[test]
    fn an_answer_is_not_kept_where_git_failed_or_shows_no_tip_of_the_base_branch() {
        let merges = Merges::default();
        let asked = [held_in("/work", "develop")];
        let start = tips(&[("develop", "d1"), ("feat/x", "x1")]);
        let no_base = tips(&[("feat/x", "x1")]);
        for (tips, told, answer) in [
            (Some(&start), None, false),
            (Some(&no_base), Some(true), true),
            (None, Some(true), true),
        ] {
            for _ in 0..2 {
                let given = listed(&merges, &asked, tips, told);
                assert_eq!(given, (vec![answer], 1), "{tips:?} {told:?}");
            }
        }
        assert!(merges.answers().is_empty());
    }

    #[test]
    fn an_answer_is_forgotten_once_a_listing_no_longer_asks_for_it() {
        let merges = Merges::default();
        let start = tips(&[("develop", "d1"), ("main", "m1")]);
        let both = [held_in("/work", "develop"), held_in("/work", "main")];
        listed(&merges, &both, Some(&start), Some(true));
        listed(&merges, &both[..1], Some(&start), Some(true));
        let kept: Vec<Asked> = merges.answers().keys().cloned().collect();
        assert_eq!(kept, both[..1]);
    }
}
