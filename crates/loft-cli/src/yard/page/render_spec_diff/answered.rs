//! A spec diff's answer to the intent as a read gives it (the Feature "Specify the intent"): what
//! `loft` derives of the answer, which is the nodes beyond the intent, and the `approval` that
//! holds it with the `spec-change` view it followed.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::{answered, gates};
use yardlog::log::{Block, Version};
use yardlog::record::answer::Answer;
use yardlog::record::datum::Datum;
use yardlog::record::line::SPEC_APPROVED;
use yardlog::{Key, YardLog, query};

use super::{lists, loft};

/// How the spec diff of `log` answers the intent: the version of the intent it answers, and the
/// nodes beyond it, each with the decisions that bear on it, by `sent`, its `approval` as [`sent`]
/// gives it. None where that `approval` holds no answer.
pub(super) fn of(log: &YardLog, sent: Option<(&Block, &Version)>) -> Option<Value> {
    let (block, version) = sent?;
    let answer = answered::answer(version)?;
    let mut fields = json!({ "beyond": beyond(log, (block, version), answer) });
    if let Some((intent, agreed)) = gates::intent_at(log, version) {
        fields["intent"] =
            json!({ "block": intent.key.to_string(), "version": agreed.key.to_string() });
    }
    Some(fields)
}

/// The keys of the nodes beyond the intent of the spec diff of `log`.
pub fn beyond_the_intent(log: &YardLog) -> Vec<Key> {
    let found = sent(log).and_then(|(block, version)| {
        let report = report(log, block, version)?;
        Some(answered::beyond(log, answered::answer(version)?, report))
    });
    (found.into_iter().flatten())
        .map(|beyond| beyond.node)
        .collect()
}

/// The keys of the nodes the spec diff of `log` names in its answer to the intent.
pub fn answer_names(log: &YardLog) -> BTreeSet<Key> {
    (sent(log)
        .and_then(|(_, version)| answered::answer(version))
        .into_iter())
    .flat_map(answered::named)
    .collect()
}

/// The version of the spec diff's `approval`, `sent` as [`sent`] gives it, where it followed the
/// `spec-change` view `view` when it was written ([`query::followed_view`]); never where it
/// followed another view, though a view placed before it since stands between them.
pub(super) fn following<'a>(
    log: &YardLog,
    sent: Option<(&Block, &'a Version)>,
    view: &Block,
) -> Option<&'a Version> {
    let (block, version) = sent?;
    let (followed, _) = query::followed_view(log, block, version)?;
    (followed.key == view.key).then_some(version)
}

/// The `spec-change` view the `approval` serving spec approved followed when it was written, and
/// the one version it keeps, while that approval waits on the person.
pub(super) fn waiting_view(log: &YardLog) -> Option<(&Block, &Version)> {
    let (block, version) = sent(log)?;
    (query::waits(log, block))
        .then(|| query::followed_view(log, block, version))
        .flatten()
}

/// The `approval` that serves spec approved and its version: the one the person approved, while
/// the gate stands passed; else the one written last.
pub(super) fn sent(log: &YardLog) -> Option<(&Block, &Version)> {
    let latest = || {
        (log.blocks())
            .filter(|block| gates::served(block).is_some_and(|gate| gate.as_str() == SPEC_APPROVED))
            .map(|block| (block, block.current()))
            .max_by_key(|(_, version)| (version.act.at, version.act.revision))
    };
    gates::spec_approval(log).or_else(latest)
}

/// The report of the `spec-change` view that the version `version` of the block `approval`
/// followed when it was written.
fn report<'a>(log: &'a YardLog, approval: &Block, version: &Version) -> Option<&'a Datum> {
    let (_, view) = query::followed_view(log, approval, version)?;
    loft(view).map(|loft| &loft.report)
}

fn beyond(log: &YardLog, (approval, version): (&Block, &Version), answer: &Answer) -> Value {
    let Some(report) = report(log, approval, version) else {
        return json!([]);
    };
    let entries: Vec<Value> = lists(&Value::from(report)).into_iter().flatten().collect();
    (answered::beyond(log, answer, report).into_iter())
        .map(|beyond| {
            let key = beyond.node.to_string();
            let node = entries.iter().find(|entry| entry["key"] == key);
            let decisions: Vec<String> = (beyond.decisions.iter())
                .map(|block| block.key.to_string())
                .collect();
            json!({ "node": node, "decisions": decisions })
        })
        .collect()
}
