//! The branch's Yard Log a command acts on: the worktree that holds the command's directory,
//! the branch it is on, and the base branch whose tip decides whether a merge closed Yard Log.
//! Yard Log is opened settled: where a merge left it unsettled, the command settles it under
//! its lock, as one Act, before it acts.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::codec::ROOT;
use yardlog::write::Facts;
use yardlog::{Actor, Time, YardLog};
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place, YARD, YardStore, YardStoreError};

use super::args::{Beyond, DEFAULT_BASE, DEFAULT_PORT, OnBranch};
use super::failure::{self, Failure};
use super::page;
use crate::out::errln;

/// The branch's Yard Log, where a command finds it.
pub struct Branch {
    pub git: YardGit,
    pub store: YardStore,
    pub beyond: Beyond,
}

impl Branch {
    /// The Yard Log of the branch the worktree holding `dir` is on, refused as [`Self::at`]
    /// refuses it.
    pub fn locate(dir: &Path, on: impl Into<OnBranch>) -> Result<Self, Failure> {
        let git = YardGit::default();
        let place = Place::locate(&git, dir)?;
        Self::at(git, place, on)
    }

    /// The Yard Log of the branch `place` is on. Refused where `on` names another branch than the
    /// one the worktree is on, before anything of Yard Log is read or written.
    pub fn at(git: YardGit, place: Place, on: impl Into<OnBranch>) -> Result<Self, Failure> {
        let on = on.into();
        hold_to(&place, on.branch.as_deref())?;
        let store = YardStore::new(place)?.finding_outbox(super::connected::mode::outbox);
        Ok(Self {
            git,
            store,
            beyond: on.page,
        })
    }

    /// The Yard Log of `branch` in the worktree whose top is `tree`, whichever branch that worktree is
    /// on now: none where its folder is not there. One that is gone is not read, so that its lock is
    /// not made in a worktree that no longer holds it.
    pub fn on(tree: &Path, branch: &str) -> Option<Self> {
        let git = YardGit::default();
        let beyond = Beyond { port: DEFAULT_PORT };
        let place = Place::locate(&git, tree).ok()?.on(branch);
        let found = Self::at(git, place, beyond).ok()?;
        found.store.folder().is_dir().then_some(found)
    }

    /// The top of the worktree whose branch's Yard Log this is.
    pub fn tree(&self) -> &Path {
        self.store.tree()
    }

    /// Where the result says it acted: the tree, the branch and the repository's common
    /// directory.
    pub fn located(&self) -> Value {
        json!({
            "tree": self.tree().display().to_string(),
            "branch": self.store.branch(),
            "commonDir": self.store.common_dir().display().to_string(),
        })
    }

    /// The result's fields that every command acting on Yard Log gives: where it acted, the
    /// revision, and the branch's Yard Log on the page.
    pub fn fields(&self, revision: u64) -> Value {
        let mut fields = self.located();
        fields["revision"] = json!(revision);
        fields["page"] = self.page();
        fields
    }

    /// The base branch a command that opens Yard Log records: the one `named` gives; else the
    /// local branch git says this one was cut from; else `default`; else `develop`.
    pub fn opening_base(
        &self,
        dir: &Path,
        named: Option<&str>,
        default: Option<&str>,
    ) -> Result<String, Failure> {
        if let Some(named) = named {
            return Ok(named.to_owned());
        }
        let cut_from = self.git.cut_from(dir, self.store.branch())?;
        Ok(cut_from.unwrap_or_else(|| default.unwrap_or(DEFAULT_BASE).to_owned()))
    }

    /// The branch's Yard Log on the page.
    pub fn page(&self) -> Value {
        page::address(self.tree(), self.store.branch(), self.beyond.port)
    }

    /// Whether the tip of the base branch `log`'s root records holds Yard Log's root, so that
    /// the merge closed it.
    pub fn closed_by_merge(&self, log: &YardLog) -> Result<bool, Failure> {
        self.base_holds(&log.root.base)
    }

    /// Whether the tip of the base branch `base`, as Yard Log's root records it, holds that root.
    pub fn base_holds(&self, base: &str) -> Result<bool, Failure> {
        Ok(self.merged_into(self.store.branch(), base)?)
    }

    /// Whether the tip of `base` holds the root of `branch`'s Yard Log, so that the merge
    /// closed it.
    pub fn merged_into(&self, branch: &str, base: &str) -> Result<bool, YardStoreError> {
        if branch == base {
            return Ok(false);
        }
        let root = format!("{YARD}/{branch}/{ROOT}");
        self.git.holds(self.tree(), base, &root)
    }

    /// What a change to an Assembly's Yard Log `log` is given that only git and the machine know:
    /// the person, the branch's head, the commits the head reaches that it did not reach when the
    /// current cycle started, and `model`, the model of the agent whose change records one. A
    /// plain Yard Log is given none of them.
    pub fn facts(&self, log: Option<&YardLog>, model: Option<String>) -> Result<Facts, Failure> {
        let Some(assembly) = log.and_then(YardLog::assembly) else {
            return Ok(Facts::default());
        };
        let tree = self.tree();
        let person = self.git.person(tree)?;
        let head = self.git.head(tree)?;
        let since = assembly.current().and_then(|cycle| cycle.head.clone());
        let commits = match &head {
            Some(head) if since.as_ref() != Some(head) => self
                .git
                .commits(tree, since.as_deref())?
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        Ok(Facts {
            person: person.name.zip(person.email),
            model,
            head,
            commits,
            state_root: None,
            mirrored: false,
        })
    }

    /// Whether Yard Log as it is held is open, and closed by its merge all the same.
    pub fn merged(&self, held: &Held) -> Result<bool, Failure> {
        match log_of(held) {
            Some(log) if !log.is_closed() => self.closed_by_merge(log),
            _ => Ok(false),
        }
    }

    /// Yard Log as it is, settled first where a merge left it unsettled; `actor` makes the
    /// settling's Act at `at`.
    pub fn open(
        &self,
        at: Time,
        actor: impl FnOnce() -> Result<Actor, Failure>,
    ) -> Result<Held, Failure> {
        let held = self.store.read()?;
        let Held::Log(log) = &held else {
            return Ok(held);
        };
        if log.root.unsettled_since.is_none() {
            return Ok(held);
        }
        let actor = actor()?;
        // Yard Log removed since it was read, as by a checkout, is left absent: nothing settles.
        let _gone = self.update(|current| match current {
            Some(mut log) => {
                yardlog::write::settle::settle(&mut log, at, actor);
                Ok((log, ()))
            }
            None => Err(Unapplied::Refused(())),
        })?;
        Ok(self.store.read()?)
    }
}

/// Refuses `place` where `named`, the branch `--branch` names, is another than the one its worktree
/// is on. It is held to the very reading of git the command then acts by, so that no switch of the
/// worktree slips between the two.
pub fn hold_to(place: &Place, named: Option<&str>) -> Result<(), Failure> {
    let Some(named) = named.filter(|named| place.checked_out.as_deref() != Some(*named)) else {
        return Ok(());
    };
    let on = match &place.checked_out {
        Some(branch) => format!("the branch `{branch}`"),
        None => "a detached HEAD".to_owned(),
    };
    Err(Failure::one(
        "branch",
        format!(
            "{}: the worktree is on {on}, not on `{named}`, the branch `--branch` names",
            place.tree.display()
        ),
    ))
}

/// Why a change under Yard Log's lock was not applied: the store failed, or the change refused
/// with `R`.
pub enum Unapplied<R> {
    Store(YardStoreError),
    Refused(R),
    Failed(Failure),
}

impl<R> From<YardStoreError> for Unapplied<R> {
    fn from(error: YardStoreError) -> Self {
        Self::Store(error)
    }
}

impl Branch {
    /// Applies `change` under Yard Log's lock: its value, or what it refused with, where it
    /// refused and nothing was written. Yard Log a change leaves open in an older format, and
    /// that the change writes, is written in this `loft`'s, so that no write leaves a field of a newer format under an older name.
    pub fn update<T, R>(
        &self,
        change: impl FnOnce(Option<YardLog>) -> Result<(YardLog, T), Unapplied<R>>,
    ) -> Result<Result<T, R>, Failure> {
        let upgraded = |current: Option<YardLog>| {
            let was = current.as_ref().map(|log| log.root.revision);
            let (mut next, value): (YardLog, T) = change(current)?;
            // Only a change that made an Act writes Yard Log; one that made none leaves it as it is.
            if !next.is_closed() && was != Some(next.root.revision) {
                yardlog::write::upgrade_format(&mut next);
            }
            Ok((next, value))
        };
        match self.store.update_with_git(Some(&self.git), upgraded) {
            Ok(updated) => {
                if let Some(unsent) = &updated.unsent {
                    errln!("{unsent}");
                }
                Ok(Ok(updated.value))
            }
            Err(Unapplied::Store(error)) => Err(error.into()),
            Err(Unapplied::Refused(refused)) => Ok(Err(refused)),
            Err(Unapplied::Failed(failure)) => Err(failure),
        }
    }

    /// A refusal's result: where it was refused, Yard Log's revision as it is `held`, and why.
    pub fn refused(&self, held: &Held, errors: Vec<Value>) -> Failure {
        Failure::Refused {
            fields: self.fields(revision_of(held)),
            errors,
        }
    }

    /// The result of a change [`Branch::update`] gave as `applied`: the located fields at the
    /// revision the change wrote, with the fields it gives beside them; or, where it refused,
    /// the refusal at Yard Log as it then is.
    pub fn answer(&self, applied: Result<(u64, Value), Value>) -> Result<Value, Failure> {
        match applied {
            Ok((revision, given)) => {
                let mut fields = self.fields(revision);
                if let (Some(fields), Value::Object(given)) = (fields.as_object_mut(), given) {
                    fields.extend(given);
                }
                Ok(fields)
            }
            Err(error) => Err(self.refused(&self.store.read()?, vec![error])),
        }
    }

    /// Refuses where Yard Log as it is `held` is open and its merge closed it all the same: an
    /// Assembly's refusal says that it is shipped.
    pub fn refuse_if_merged(&self, held: &Held) -> Result<(), Failure> {
        if self.merged(held)? {
            let message = if log_of(held).is_some_and(|log| log.assembly().is_some()) {
                SHIPPED
            } else {
                "Yard Log is closed: the base branch holds it, so the merge closed it"
            };
            return Err(self.refused(held, vec![failure::error("closed", message)]));
        }
        Ok(())
    }
}

/// What a change refused to a shipped Assembly says (the Feature "Ship an Assembly").
pub const SHIPPED: &str =
    "the Assembly is shipped: it takes no record but its merge and its publish";

/// The error of a change refused since Yard Log `log` is closed, which says `message`, or that
/// the Assembly is shipped where its merge closed it.
pub fn closed(log: Option<&YardLog>, message: &str) -> Value {
    let shipped = log
        .and_then(YardLog::assembly)
        .is_some_and(|assembly| assembly.merged.is_some() && assembly.dropped.is_none());
    failure::error("closed", if shipped { SHIPPED } else { message })
}

/// The error of a change to a branch that has no Yard Log.
pub fn absent() -> Value {
    failure::error("absent", "the branch has no Yard Log")
}

/// The revision of Yard Log as it is held: 0 where the branch has none.
pub fn revision_of(held: &Held) -> u64 {
    match held {
        Held::Log(log) => log.root.revision,
        Held::Absent | Held::Newer(_) => 0,
    }
}

/// Yard Log as it is held, where it is one this `loft` reads.
pub fn log_of(held: &Held) -> Option<&YardLog> {
    match held {
        Held::Log(log) => Some(log),
        Held::Absent | Held::Newer(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use yardlog::{Actor, Agent, Key, Time, YardLog};
    use yardlog_store::git::YardGit;
    use yardlog_store::{Held, Place, YardStoreError};

    use super::{Branch, Failure};
    use crate::yard::args::{Beyond, OnBranch};

    /// The worktree at `dir`, in which there is no repository, as git once said it is on `feat/x`.
    fn place(dir: &Path) -> Place {
        Place {
            tree: dir.to_owned(),
            branch: Some("feat/x".to_owned()),
            checked_out: Some("feat/x".to_owned()),
            common_dir: dir.join(".git"),
            git_yard: dir.join(".git").join("yard"),
        }
    }

    #[test]
    fn the_branch_named_is_held_against_the_place_given_as_git_said_it_and_git_is_not_asked_again()
    {
        let dir = std::env::temp_dir().join(format!("loft-branch-{}", Key::mint()));
        let at = |place, named: &str| {
            let on = OnBranch {
                branch: Some(named.to_owned()),
                page: Beyond { port: 7411 },
            };
            Branch::at(YardGit::default(), place, on).map_err(Failure::message)
        };
        assert!(at(place(&dir), "feat/x").is_ok());
        // Taken as on another branch, the worktree is still on the one git said.
        for place in [place(&dir), place(&dir).on("feat/y")] {
            let Err(message) = at(place, "feat/y") else {
                panic!("another branch is refused");
            };
            assert!(
                message.contains("on the branch `feat/x`, not on `feat/y`"),
                "{message}"
            );
        }
        assert!(!dir.exists(), "nothing is written");
    }

    #[test]
    fn yard_log_removed_while_it_is_settled_is_found_absent() {
        let dir = std::env::temp_dir().join(format!("loft-branch-{}", Key::mint()));
        let Ok(branch) = Branch::at(YardGit::default(), place(&dir), Beyond { port: 7411 }) else {
            panic!("the branch's Yard Log is found");
        };
        let at = Time::from_unix_seconds(1_792_670_400).unwrap();
        let agent = Agent::main("session-a");
        branch
            .store
            .update(|_| {
                let mut log = YardLog::open("feat/x", "develop", at, agent.clone());
                log.root.unsettled_since = Some(0);
                Ok::<_, YardStoreError>((log, ()))
            })
            .unwrap();
        let folder = branch.store.folder();
        let held = branch.open(at, || {
            // Between the read and the settling, a checkout or `git clean` removes the folder.
            fs::remove_dir_all(&folder).unwrap();
            Ok(Actor::Agent(agent.clone()))
        });
        let written = folder.exists();
        fs::remove_dir_all(&dir).ok();
        assert!(matches!(held, Ok(Held::Absent)));
        assert!(!written, "nothing is written");
    }
}
