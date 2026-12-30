//! A change an agent makes to Yard Log other than writing blocks: withdrawing a submission or
//! closing Yard Log. Each is applied under Yard Log's lock, settled first, and refused, with
//! nothing written, where Yard Log's rules do not allow it.

use std::path::Path;

use serde_json::Value;
use yardlog::write::Facts;
use yardlog::write::respond::Refused;
use yardlog::{Agent, Time, YardLog};

use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::read::base_facts::{self, Learn};
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

/// Applies `change` to the branch's Yard Log for the calling agent at the time the clock gives,
/// with what git knows for an Assembly, and what `learn` asks of its base, learned before Yard
/// Log's lock is taken, and gives the result's fields at the revision it returns.
pub fn apply(
    dir: &Path,
    (writer, beyond): (Writer, Beyond),
    follows: Follows,
    learn: &Learn,
    change: impl FnOnce(&mut YardLog, Agent, Time, &Facts) -> Result<u64, Refused>,
) -> Result<Value, Failure> {
    let named = writer.tree.clone();
    let caller = Caller::new(&writer.into());
    let dir = target(dir, named.as_deref(), caller.agent.as_ref(), follows)?;
    let branch = Branch::locate(&dir, beyond)?;
    let at = crate::yard::now()?;
    let agent = caller.agent().clone();
    let settler = agent.clone();
    let held = branch.open(at, || Ok(yardlog::Actor::Agent(settler)))?;
    let held = crate::yard::session::carry_on::carry_on(&branch, held, &agent, at)?;
    branch.refuse_if_merged(&held)?;
    let base = base_facts::learned(&branch, &held, learn);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        // Read under the lock, as a write's is: a withdrawal may leave nothing waiting, and so
        // start a cycle whose Act no version written meanwhile may come after.
        let at = crate::yard::now().map_err(Unapplied::Failed)?;
        let facts = branch.facts_with(&log, base).map_err(Unapplied::Failed)?;
        let revision = change(&mut log, agent, at, &facts)
            .map_err(|refused| Unapplied::Refused(refusal(&refused)))?;
        Ok((log, revision))
    })?;
    match applied {
        Ok(revision) => {
            wrote(caller.agent(), branch.tree(), at);
            Ok(branch.fields(revision))
        }
        Err(error) => Err(branch.refused(&branch.store.read()?, vec![error])),
    }
}

/// The error a refused change reports.
pub fn refusal(refused: &Refused) -> Value {
    let kind = match refused {
        Refused::Closed => "closed",
        Refused::NoBlock(_) => "no-block",
        Refused::Invalid { .. } => "invalid",
        Refused::NoSubmission(_) => "no-submission",
        Refused::NotOpen { .. } => "not-open",
        Refused::NotMain => "not-main",
        Refused::NoLongerWaits { .. } => "no-longer-waits",
    };
    failure::error(kind, &refused.to_string())
}
