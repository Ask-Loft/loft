//! The branch's Yard Log a command acts on: the worktree that holds the command's directory,
//! the branch it is on, and the base branch whose tip decides whether a merge closed Yard Log.
//! Yard Log is opened settled: where a merge left it unsettled, the command settles it under
//! its lock, as one Act, before it acts.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::base_move::BaseFacts;
use yardlog::assembly::is_shipped;
use yardlog::codec::ROOT;
use yardlog::record::body::SubAssemblyLog;
use yardlog::write::Facts;
use yardlog::{Actor, Time, YardLog, YardLogKey};
use yardlog_store::git::{OpeningBase, Worktree, YardGit};
use yardlog_store::{Held, Place, Unfound, YARD, YardStore, YardStoreError};

use super::args::{Beyond, DEFAULT_BASE, DEFAULT_PORT};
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
    /// The Yard Log of the branch the worktree holding `dir` is on.
    pub fn locate(dir: &Path, beyond: Beyond) -> Result<Self, Failure> {
        let git = YardGit::default();
        let place = Place::locate(&git, dir)?;
        Self::at(git, place, beyond)
    }

    /// The Yard Log of the branch `place` is on.
    pub fn at(git: YardGit, place: Place, beyond: Beyond) -> Result<Self, Failure> {
        Ok(Self::holding(git, YardStore::new(place)?, beyond))
    }

    /// The branch whose Yard Log `store` holds, each write of it copied into the outbox where
    /// connected mode is on.
    fn holding(git: YardGit, store: YardStore, beyond: Beyond) -> Self {
        let store = store.with_outbox(super::connected::flush::outbox());
        Self { git, store, beyond }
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
    /// local branch git says this one was cut from; else `default`; else `develop`; and whether
    /// the repository holds it.
    pub fn opening_base(
        &self,
        dir: &Path,
        named: Option<&str>,
        default: Option<&str>,
    ) -> Result<OpeningBase, Failure> {
        let default = default.unwrap_or(DEFAULT_BASE);
        Ok((self.git).opening_base(dir, self.store.branch(), named, default)?)
    }

    /// The person, as git names them for the repository: their name and email.
    ///
    /// # Errors
    ///
    /// git fails, or names no `user.name` and `user.email`.
    pub fn person(&self) -> Result<(String, String), Failure> {
        let person = self.git.person(self.tree())?;
        match (person.name, person.email) {
            (Some(name), Some(email)) => Ok((name, email)),
            _ => Err(Failure::one(
                "person",
                "git gives no `user.name` and `user.email` for the repository, which name the \
                 person",
            )),
        }
    }

    /// The branch's Yard Log on the page.
    pub fn page(&self) -> Value {
        page::address(self.tree(), self.store.branch(), self.beyond.port)
    }

    /// The branch `on`, beside this one, with its Yard Log, whole, as the worktree on it holds it;
    /// where `key` names a sub-assembly's, only the Yard Log with that key.
    ///
    /// # Errors
    ///
    /// No worktree on `on` holds its Yard Log, the one there is not the one `key` names, or it
    /// does not read.
    pub fn log_on(&self, on: &str, key: Option<YardLogKey>) -> Result<(Self, YardLog), Unfound> {
        let (store, log) = self.store.log_on(&self.git, on, key)?;
        Ok((self.beside(store), log))
    }

    /// The branch of the main Assembly whose Yard Log's key is `key`, beside this one, with that
    /// Yard Log, whole, as the worktree on the main's branch holds it.
    ///
    /// # Errors
    ///
    /// No worktree holds it, or it does not read.
    pub fn main_by_key(&self, key: YardLogKey) -> Result<(Self, YardLog), Unfound> {
        let (store, log) = self.store.main_by_key(&self.git, key)?;
        Ok((self.beside(store), log))
    }

    /// The branch, beside this one, whose Yard Log a lookup found in `store`.
    fn beside(&self, store: YardStore) -> Self {
        Self::holding(YardGit::default(), store, self.beyond.clone())
    }

    /// The branch of the main Assembly of the sub-assembly whose Yard Log is `log`, on this
    /// branch, beside this one, with the main's Yard Log, whole, as the worktree on the main's
    /// branch holds it (the Features "Accept a sub-assembly's part in its main" and "Follow the
    /// base"); or why there is none.
    ///
    /// # Errors
    ///
    /// `log` names no main, no worktree holds the main's Yard Log, or it does not read.
    pub fn main_of(&self, log: &YardLog) -> Result<(Self, YardLog), String> {
        let key = (log.main_ref().map(|main| main.key))
            .ok_or_else(|| "Yard Log names no main Assembly".to_owned())?;
        self.main_by_key(key).map_err(|unfound| {
            unfound.said(|| {
                format!(
                    "no worktree holds the main Assembly's Yard Log, {key}: the sub-assembly reads \
                     its part from the worktree on the main's branch"
                )
            })
        })
    }

    /// The branch of the sub-assembly that runs at `started`, beside this main's branch, with its
    /// Yard Log, whole, as the worktree on its branch holds it (the Features "Accept a
    /// sub-assembly's part in its main" and "See a split feature"); or why there is none. It is
    /// looked for among `worktrees` where the caller listed the repository's worktrees once for
    /// several sub-assemblies.
    ///
    /// # Errors
    ///
    /// No worktree on its branch holds its Yard Log, the one there is another's, or it does not
    /// read.
    pub fn sub_assembly(
        &self,
        started: &SubAssemblyLog,
        worktrees: Option<&[Worktree]>,
    ) -> Result<(Self, YardLog), String> {
        let (on, key) = (&started.branch, started.key);
        let found = match worktrees {
            Some(worktrees) => (self.store).log_among(&self.git, worktrees, on, Some(key)),
            None => self.store.log_on(&self.git, on, Some(key)),
        };
        let found = found.map(|(store, log)| (self.beside(store), log));
        found.map_err(|unfound| {
            unfound
                .said(|| format!("no worktree on `{on}` holds the sub-assembly's Yard Log, {key}"))
        })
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
            ..Facts::default()
        })
    }

    /// What [`Branch::facts`] gives a change to `log` that records no model, with `base`, what git
    /// and the specification say of the Assembly's base, learned before Yard Log's lock was taken
    /// (the Feature "Follow the base").
    pub fn facts_with(&self, log: &YardLog, base: BaseFacts) -> Result<Facts, Failure> {
        Ok(Facts {
            base,
            ..self.facts(Some(log), None)?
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
    /// refused and nothing was written. Yard Log a change finds open in an older format, and
    /// that the change writes, is written in this `loft`'s, the write that closes it included, so
    /// that no write leaves a field of a newer format under an older name; Yard Log found closed
    /// keeps the format it was closed in.
    pub fn update<T, R>(
        &self,
        change: impl FnOnce(Option<YardLog>) -> Result<(YardLog, T), Unapplied<R>>,
    ) -> Result<Result<T, R>, Failure> {
        let upgraded = |current: Option<YardLog>| {
            let was = current.as_ref().map(|log| log.root.revision);
            let found_open = current.as_ref().is_none_or(|log| !log.is_closed());
            let (mut next, value): (YardLog, T) = change(current)?;
            // Only a change that made an Act writes Yard Log; one that made none leaves it as it is.
            if found_open && was != Some(next.root.revision) {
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

    /// Applies `change` under its lock to the Yard Log this branch holds, another than the
    /// command's own, in a write of its own: the change's value, or what it refused with; or, in
    /// words, why nothing was written: `gone`, where the worktree holds that Yard Log no longer,
    /// or the write's failure. Whether to settle it first, and what to record once it is written,
    /// is the caller's.
    pub fn write_beside<T, R>(
        &self,
        gone: &str,
        change: impl FnOnce(&mut YardLog) -> Result<T, Unapplied<R>>,
    ) -> Result<Result<T, R>, String> {
        let applied = self.update(|current| {
            let mut log = current.ok_or_else(|| Unapplied::Failed(Failure::one("absent", gone)))?;
            let value = change(&mut log)?;
            Ok((log, value))
        });
        applied.map_err(|failure| failure.said())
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
        .is_some_and(|assembly| is_shipped(assembly, false));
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

    use yardlog::{Actor, Agent, Key, Time, YardLog};
    use yardlog_store::git::YardGit;
    use yardlog_store::{Held, Place, YardStoreError};

    use super::Branch;
    use crate::yard::args::Beyond;

    #[test]
    fn yard_log_removed_while_it_is_settled_is_found_absent() {
        let dir = std::env::temp_dir().join(format!("loft-branch-{}", Key::mint()));
        let place = Place {
            tree: dir.clone(),
            branch: Some("feat/x".to_owned()),
            checked_out: Some("feat/x".to_owned()),
            common_dir: dir.join(".git"),
            git_yard: dir.join(".git").join("yard"),
        };
        let Ok(branch) = Branch::at(YardGit::default(), place, Beyond { port: 7411 }) else {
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
