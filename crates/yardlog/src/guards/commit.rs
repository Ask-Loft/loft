//! The rules over a commit that changes `spec/` (the Features "Guard each mode" and "Specify the
//! intent"): a commit that continues a stopped rebase or merge of the base is let through; one
//! whose `spec/` holds the state root the gate spec approved pinned, the commit the agent makes
//! once the person approved, passed the gate already, at any station; any other is refused past
//! Specify. `spec/` is committed alone, as the working tree holds it, and only once the
//! specification passes its gate.

use super::{Approval, Breach, Facts, File, Place, Rule, gate, specify};
use crate::modes::Mode;

/// The breach of a commit of `files` by an agent in `mode`, where `left_behind` names the files
/// under `spec/` the commit would leave as they differ from the working tree and `ignored` those
/// git ignores; none where the commit holds no file under `spec/`.
pub(super) fn commit(
    mode: Mode,
    files: &[File],
    left_behind: &[String],
    ignored: &[String],
    facts: Facts,
) -> Option<Breach> {
    let breach = |rule, what: &'static str, steps| Breach {
        rule,
        mode,
        what: what.into(),
        steps,
    };
    let spec: Vec<&str> = files
        .iter()
        .filter(|file| file.place() == Place::Spec)
        .filter_map(|file| file.path.as_deref())
        .collect();
    if spec.is_empty() || specify::continues(&spec, facts) {
        return None;
    }
    let pinned = facts.gate.pinned_at_root;
    if !pinned && let Some(breach) = specify::outside_specify(mode, facts) {
        return Some(breach);
    }
    let facts = facts.gate;
    if files.iter().any(|file| file.place() == Place::Elsewhere) {
        return Some(breach(
            Rule::SpecAndCodeInOneCommit,
            "one commit holds files under `spec/` and files elsewhere in the tree.",
            vec![format!(
                "Commit {} alone, then the other files.",
                spec.join(", ")
            )],
        ));
    }
    let mut steps: Vec<String> = [
        (
            ignored,
            "Remove the files git ignores under `spec/`, or stop ignoring them: {}.",
        ),
        (
            left_behind,
            "Stage all of `spec/` with `git add spec/`: {} differ.",
        ),
    ]
    .into_iter()
    .filter(|(paths, _)| !paths.is_empty())
    .map(|(paths, step)| step.replace("{}", &paths.join(", ")))
    .collect();
    if !steps.is_empty() {
        steps.push("Commit `spec/` again.".to_owned());
        return Some(breach(
            Rule::SpecCommitDiffersFromTree,
            "the commit would not hold `spec/` as the working tree holds it, the state the gate checked.",
            steps,
        ));
    }
    let open = facts.checks_pass != Some(true)
        || !facts.view_at_root
        || !(facts.preapproved || facts.approval == Approval::Approved);
    (open && !pinned).then(|| {
        breach(
            Rule::SpecCommitBeforeGate,
            "`spec/` is committed before the specification passes its gate.",
            gate(facts, false),
        )
    })
}
