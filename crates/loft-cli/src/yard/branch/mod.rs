//! The branch's Yard Log a command acts on: the worktree that holds the command's directory,
//! the branch it is on, and the base branch whose tip decides whether a merge closed Yard Log.
//! Yard Log is opened settled: where a merge left it unsettled, the command settles it under
//! its lock, as one Act, before it acts. An Assembly's merge that the base branch shows is
//! recorded as git gives it when the Assembly's own worktree opens it, and when a publish is
//! recorded from the base branch's.

#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::{Value, json};
use yardlog::record::assembly::Assembly;
use yardlog::record::keys::YardLogKey;
use yardlog::write::Facts;
use yardlog::write::ship::{self, Shown, Unshipped};
use yardlog::{Actor, Time, YardLog};
use yardlog_store::ancestry::{Arrival, Heads};
use yardlog_store::git::{RootFile, YardGit};
use yardlog_store::{Held, Place, YardStore, YardStoreError};

use crate::out::errln;
use crate::yard::args::{Beyond, DEFAULT_BASE, DEFAULT_PORT, OnBranch};
use crate::yard::failure::{self, Failure};
use crate::yard::page::{self, sessions};

/// The branch's Yard Log, where a command finds it.
pub struct Branch {
    pub git: YardGit,
    pub store: YardStore,
    pub beyond: Beyond,
}

impl Branch {
    /// The Yard Log of the branch the worktree holding `dir` is on, refused as [`located`] refuses
    /// it, before anything of Yard Log is read or written.
    pub fn locate(dir: &Path, on: impl Into<OnBranch>) -> Result<Self, Failure> {
        let on = on.into();
        let git = YardGit::default();
        let place = located(&git, dir, on.branch.as_deref())?;
        Self::at(git, place, on.page)
    }

    /// The Yard Log of the branch `place` is on.
    pub fn at(git: YardGit, place: Place, beyond: Beyond) -> Result<Self, Failure> {
        let store = YardStore::new(place)?.finding_outbox(crate::yard::connected::mode::outbox);
        Ok(Self { git, store, beyond })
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

    /// Whether the tip of the base branch `base`, as Yard Log's root records it, holds that root,
    /// told by Yard Log's `key`, and this branch was merged into it ([`Branch::merged_into`]).
    pub fn base_holds(&self, base: &str, key: YardLogKey) -> Result<bool, Failure> {
        Ok(self.merged_into(self.store.branch(), base, key)?)
    }

    /// Whether the tip of `base` holds the root of `branch`'s Yard Log, told by its `key`, and
    /// `branch` was merged into it, so that the merge closed that Yard Log.
    pub fn merged_into(
        &self,
        branch: &str,
        base: &str,
        key: YardLogKey,
    ) -> Result<bool, YardStoreError> {
        Ok(self.merge_of(branch, base, key)?.is_some())
    }

    /// The commit that merged `branch` into the base branch `base`, whose tip holds its Yard Log's
    /// root, told by its `key`: an earlier branch of the same name may have left another there. A
    /// root that came with another branch, merged before this one, does not count.
    fn merge_of(
        &self,
        branch: &str,
        base: &str,
        key: YardLogKey,
    ) -> Result<Option<Arrival>, YardStoreError> {
        if branch == base {
            return Ok(None);
        }
        let root = RootFile::of(branch, key);
        self.git.own_merge(self.tree(), base, branch, &root)
    }

    /// What a change to an Assembly's Yard Log `log` is given that only git and the machine know:
    /// the person, the branch's head, the commits the head reaches that it did not reach when the
    /// current cycle started, when its agents were heard, and `model`, the model of the agent
    /// whose change records one. A plain Yard Log is given none of them.
    pub fn facts(&self, log: Option<&YardLog>, model: Option<String>) -> Result<Facts, Failure> {
        let Some((log, assembly)) = log.and_then(|log| Some((log, log.assembly()?))) else {
            return Ok(Facts::default());
        };
        let tree = self.tree();
        let person = self.git.person(tree)?;
        let head = self.git.head(tree)?;
        let since = cycle_head(assembly);
        let commits = match &head {
            Some(head) if since != Some(head.as_str()) => {
                self.git.commits(tree, since)?.unwrap_or_default()
            }
            _ => Vec::new(),
        };
        Ok(Facts {
            person: person.name.zip(person.email),
            model,
            head,
            commits,
            heard: sessions::agents_heard(log),
            state_root: None,
            mirrored: false,
        })
    }

    /// Whether Yard Log as it is held is merged though it does not say so ([`Branch::on_base`]).
    pub fn merged(&self, held: &Held) -> Result<bool, Failure> {
        log_of(held).map_or(Ok(false), |log| self.on_base(log))
    }

    /// Whether the base branch holds `log`, asked of git only where its answer counts
    /// ([`ship::may_be_merged`]).
    pub fn on_base(&self, log: &YardLog) -> Result<bool, Failure> {
        Ok(ship::may_be_merged(log) && self.base_holds(&log.root.base, log.root.key)?)
    }

    /// Yard Log as it is, settled first where a merge left it unsettled, and with the merge the
    /// base branch shows recorded where the worktree is on the Assembly's own branch; `actor`
    /// makes their Act at `at`. A merge that `actor` cannot name anyone to record, as where git
    /// names no person, is left to a later command where nothing needs settling: the base branch
    /// holds Yard Log all the same. Any other failure of `actor` stops the command.
    pub fn open(
        &self,
        at: Time,
        actor: impl FnOnce() -> Result<Actor, Failure>,
    ) -> Result<Held, Failure> {
        let held = self.store.read()?;
        let Held::Log(log) = &held else {
            return Ok(held);
        };
        let unsettled = log.root.unsettled_since.is_some();
        let sighting = self.sighted(log, false)?;
        if !unsettled && sighting.is_none() {
            return Ok(held);
        }
        let actor = match actor() {
            Ok(actor) => actor,
            Err(failure) if !unsettled && failure.names_no_person() => return Ok(held),
            Err(failure) => return Err(failure),
        };
        // Yard Log removed since it was read, as by a checkout, is left absent: nothing settles.
        let _gone = self.update(|current| match current {
            Some(mut log) => {
                if unsettled {
                    yardlog::write::settle::settle(&mut log, at, actor.clone());
                }
                if let Some(sighting) = sighting {
                    sighting.record(&mut log, actor, at);
                }
                Ok((log, ()))
            }
            None => Err(Unapplied::Refused(())),
        })?;
        Ok(self.store.read()?)
    }

    /// What git shows of the merge of the Assembly whose Yard Log is `log`, for a publish recorded
    /// from the worktree that `loft yard published` took as on its base branch: the recorded base
    /// branch, the local branch that stands for it, or one along the stack ([`Branch::sighted`]).
    pub fn sighting_from_base(&self, log: &YardLog) -> Result<Option<Sighting>, Failure> {
        self.sighted(log, true)
    }

    /// What git shows of the merge of the Assembly whose Yard Log is `log`, where Yard Client
    /// records it (the Feature "Ship an Assembly"): the Assembly awaits its merge and its base
    /// branch holds Yard Log. The worktree is on the Assembly's own branch, which it may have left
    /// since a run whose end is recorded now began, or `from_base`, a publish that checked its
    /// branch itself. Only on the Assembly's own branch does the end of the cycle record the head
    /// and the commits: the commit a worktree on the base branch checks out is that branch's own.
    fn sighted(&self, log: &YardLog, from_base: bool) -> Result<Option<Sighting>, Failure> {
        if !ship::awaits_merge(log) {
            return Ok(None);
        }
        let Some(shown) = self.shown(log, &log.root.base)? else {
            return Ok(None);
        };
        let facts = if from_base {
            Facts {
                heard: sessions::agents_heard(log),
                ..Facts::default()
            }
        } else if self.git.branch(self.tree())?.as_deref() != Some(self.store.branch()) {
            return Ok(None);
        } else {
            self.facts(Some(log), None)?
        };
        Ok(Some(Sighting { shown, facts }))
    }

    /// The merge that `base` shows of the Assembly whose Yard Log is `log`, where that branch holds
    /// Yard Log and the Assembly's was merged into it. The Assembly's head is its branch, named in
    /// full so that no tag of its name stands for it, or, once that is deleted or a later branch has
    /// its name, the head the cycle under way recorded at its start. That recorded head also tells a
    /// merge commit the branch held before the cycle, as from a pull, from one the base branch made.
    pub fn shown(&self, log: &YardLog, base: &str) -> Result<Option<Shown>, Failure> {
        let Some(arrival) = self.merge_of(self.store.branch(), base, log.root.key)? else {
            return Ok(None);
        };
        let (tree, root) = (self.tree(), self.store.root_file(log.root.key));
        let heads = Heads {
            branch: &format!("refs/heads/{}", self.store.branch()),
            recorded: log.assembly().and_then(cycle_head),
        };
        let took_over = (self.git).took_over(tree, base, &heads, &root, &arrival)?;
        Ok(Some(((arrival.commit, arrival.at), took_over)))
    }
}

/// The head that the current cycle of `assembly` recorded at its start.
fn cycle_head(assembly: &Assembly) -> Option<&str> {
    assembly.current()?.head.as_deref()
}

/// What git shows of an Assembly's merge, read before Yard Log's lock is taken: the merge its base
/// branch shows, and what the end of the cycle is given, the commit checked out among it.
pub struct Sighting {
    shown: Shown,
    facts: Facts,
}

impl Sighting {
    /// Records in `log`, by `actor` at `at`, the merge this shows, dated as git gives it, where
    /// the Assembly still awaits it under Yard Log's lock.
    pub fn record(self, log: &mut YardLog, actor: Actor, at: Time) {
        let merge = ship::merge_from_base(log, self.shown);
        ship::seen(log, merge, (actor, at), &self.facts);
    }
}

/// The worktree that holds `dir`, refused where it is not on `named`, the branch `--branch` names.
pub fn located(git: &YardGit, dir: &Path, named: Option<&str>) -> Result<Place, Failure> {
    let place = Place::locate(git, dir)?;
    hold_to(&place, named)?;
    Ok(place)
}

/// Refuses `place` where `named`, the branch `--branch` names, is another than the one its worktree
/// is on. It is held to the very reading of git the command then acts by, so that the command
/// reaches the Yard Log of the branch named or none. A switch of the worktree after that reading,
/// as while a write waits for Yard Log's lock, is not seen: the write goes to the folder of the
/// branch named all the same.
fn hold_to(place: &Place, named: Option<&str>) -> Result<(), Failure> {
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

    /// Refuses where Yard Log as it is `held` is merged though it does not say so: an Assembly's
    /// refusal says that it is shipped.
    pub fn refuse_if_merged(&self, held: &Held) -> Result<(), Failure> {
        if self.merged(held)? {
            let error = if log_of(held).is_some_and(|log| log.assembly().is_some()) {
                shipped()
            } else {
                let message =
                    "Yard Log is closed: the base branch holds it, so the merge closed it";
                failure::error("closed", message)
            };
            return Err(self.refused(held, vec![error]));
        }
        Ok(())
    }
}

/// The error of a change refused to a shipped Assembly (the Feature "Ship an Assembly").
fn shipped() -> Value {
    failure::error("closed", &Unshipped::Shipped.to_string())
}

/// The error of a change to Yard Log `log`, whose recorded merge shipped its Assembly; none where
/// it records none.
pub fn shipped_by_record(log: &YardLog) -> Option<Value> {
    let assembly = log.assembly()?;
    (assembly.merged.is_some() && assembly.dropped.is_none()).then(shipped)
}

/// The error of a change refused since Yard Log `log` is closed, which says `message`, or that
/// the Assembly is shipped where its merge closed it.
pub fn closed(log: Option<&YardLog>, message: &str) -> Value {
    (log.and_then(shipped_by_record)).unwrap_or_else(|| failure::error("closed", message))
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
