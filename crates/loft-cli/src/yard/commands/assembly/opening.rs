//! The first write of `loft yard assembly start`, whichever Assembly it opens, a sub-assembly
//! included: made under the branch's lock and refused where the branch has a Yard Log by then; it
//! gives the Assembly opened, at the station its current cycle is at, and each stage it wrote. And
//! the refusals every start makes of its branch.

use serde_json::{Value, json};
use yardlog::record::body::Kind;
use yardlog::write::{Refusal, Written};
use yardlog::{YardLog, YardLogKey};

use crate::yard::branch::{Branch, Unapplied};
use crate::yard::failure::{self, Failure};

/// Opens the Yard Log of `branch`, which has none, as `open` makes it, under the branch's lock,
/// and saves it unless `open` refuses with an error or fails. Gives the result's fields at the
/// revision written, with Yard Log's key.
pub(super) fn first_write(
    branch: &Branch,
    open: impl FnOnce() -> Result<(YardLog, Written), Unapplied<Value>>,
) -> Result<(Value, YardLogKey), Failure> {
    let name = branch.store.branch().to_owned();
    let applied = branch.update(|current| {
        if current.is_some() {
            return Err(Unapplied::Refused(has_log(&name)));
        }
        let (log, written) = open()?;
        let (fields, key) = (assembly(&log, &written), log.root.key);
        Ok((log, ((written.revision, fields), key)))
    })?;
    match applied {
        Ok((written, key)) => Ok((branch.answer(Ok(written))?, key)),
        Err(refused) => Err(branch.refused(&branch.store.read()?, vec![refused])),
    }
}

/// The failure of a first write that `loft` refused to make, which a well-formed opening never
/// causes.
pub(super) fn invalid(refusal: &Refusal) -> Unapplied<Value> {
    Unapplied::Failed(Failure::one("invalid", refusal.to_string()))
}

/// The Assembly the start opened, at the station its current cycle is at, and each stage it
/// wrote, with its key.
fn assembly(log: &YardLog, written: &Written) -> Value {
    let key = log.root.key;
    let section = log.assembly().expect("a start opens an Assembly");
    let stages: Vec<Value> = (written.blocks.iter())
        .filter(|(id, _)| log.find(id).is_some_and(|block| block.kind == Kind::Stage))
        .map(|(id, key)| json!({ "id": id.as_str(), "key": key.to_string() }))
        .collect();
    let station = section.current().map(|cycle| cycle.station.as_str());
    json!({
        "assembly": {
            "key": key.to_string(),
            "short": key.short(),
            "name": section.name,
            "line": section.line.name,
            "station": station,
        },
        "stages": stages,
    })
}

pub(super) fn has_log(branch: &str) -> Value {
    failure::error(
        "exists",
        &format!(
            "the branch `{branch}` already has a Yard Log; an Assembly opens its branch's Yard \
             Log, so cut a branch for it first"
        ),
    )
}

pub(super) fn own_base(branch: &str) -> Value {
    failure::error(
        "base",
        &format!(
            "the base branch would be `{branch}`, the branch itself; an Assembly needs a branch \
             of its own, cut from its base branch"
        ),
    )
}

/// The refusal of the base `base`, which names no branch of the repository: one `--base` named,
/// where `named`, else the default base, which a start records where git names no local branch
/// its branch was cut from.
pub(super) fn missing_base(base: &str, named: bool) -> Value {
    let found = if named {
        format!("`--base` names `{base}` as the base branch")
    } else {
        format!(
            "git names no local branch this one was cut from, so the base branch would be the \
             default base `{base}` (`--default-base`, or the Loft mod's `baseBranch` setting)"
        )
    };
    failure::error(
        "base",
        &format!(
            "{found}, and the repository holds neither a local branch nor a remote-tracking \
             branch of that name; start again naming as the base the branch this one was cut \
             from, with `--base`"
        ),
    )
}
