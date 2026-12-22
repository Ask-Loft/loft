//! The guards (the Features "Guard each mode" and "Choose how strictly the guards act", the
//! decision "Guards hold each mode to its work"): fixed rules over an agent's mode, the action it
//! starts and facts read without judgment. A rule the action breaks is a breach, which names the
//! rule, the mode and the steps that let the action through; the repository's level then turns
//! it into a refusal, a word to the agent or a record for the page. It performs no I/O: the hooks
//! and `loft yard write` read the facts and act on the response.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::{Component, Path};

use crate::modes::Mode;
use crate::record::assembly::Assembly;

mod following;
mod paused;
mod specify;
#[cfg(test)]
mod tests;

pub use following::{Follow, Integration, Unseen, active_tasks, follow_rule};
pub use specify::past_specify;

/// Where a file lies, for the guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Under the tree's `spec/`.
    Spec,
    /// Elsewhere in the tree.
    Elsewhere,
    /// The trace file or Yard Log's files: neither under `spec/` nor elsewhere.
    Neither,
    /// Outside the tree.
    Outside,
}

/// A file an action touches: its path relative to the tree, none where it lies outside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: Option<String>,
}

impl File {
    /// The file at `path`, relative to the tree whose root is `root`.
    #[must_use]
    pub fn at(root: &Path, path: &Path) -> Self {
        let relative = path.strip_prefix(root).ok().filter(|relative| {
            relative
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        });
        Self {
            path: relative.map(|relative| relative.to_string_lossy().replace('\\', "/")),
        }
    }

    /// The file at `path`, already relative to the tree.
    #[must_use]
    pub fn relative(path: &str) -> Self {
        Self {
            path: Some(path.trim_start_matches("./").to_owned()),
        }
    }

    /// Where the file lies.
    #[must_use]
    pub fn place(&self) -> Place {
        match self.path.as_deref() {
            None => Place::Outside,
            // The trace file, and the lock and labels only a publish writes, named here as the
            // Format names them: neither model depends on the other.
            Some("loft.trace.yaml" | "loft.lock.json" | "spec/labels.yaml") => Place::Neither,
            Some(path) if path.starts_with(".yard/") => Place::Neither,
            Some(path) if path.starts_with("spec/") => Place::Spec,
            Some(_) => Place::Elsewhere,
        }
    }

    fn markdown(&self) -> bool {
        self.path.as_deref().is_some_and(|path| {
            Path::new(path).extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
            })
        })
    }
}

/// What an agent starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// An edit of these files, one or a patch of several.
    Edit(Vec<File>),
    /// A commit of these files, the ones staged and, with `--all`, the tracked ones changed,
    /// the paths under `spec/` whose content in the working tree it would not hold, and the
    /// files under `spec/` git ignores, which no commit holds.
    Commit {
        files: Vec<File>,
        left_behind: Vec<String>,
        ignored: Vec<String>,
    },
    /// The end of a session's main agent's turn, already kept going once or not.
    TurnEnd { kept_going: bool },
    /// Making a stage `active`.
    StageActive,
    /// Sending a plan.
    PlanSent,
    /// Sending an approval.
    ApprovalSent,
    /// A rebase, a merge or a pull that brings an Assembly's base into its branch.
    FollowBase(Follow),
    /// Any other tool call, which only the pause of an Assembly holds.
    ToolCall,
}

impl Action {
    /// Whether no rule but the pause of an Assembly can break the action, in any mode and under
    /// any other facts: an edit of files that lie neither under `spec/` nor elsewhere in the tree,
    /// a commit of no file under `spec/`, any other tool call, and a turn's end already kept going
    /// once. A guard reads no other fact for it.
    #[must_use]
    pub fn inert(&self) -> bool {
        match self {
            Self::Edit(files) => files
                .iter()
                .all(|file| matches!(file.place(), Place::Neither | Place::Outside)),
            Self::Commit { files, .. } => files.iter().all(|file| file.place() != Place::Spec),
            Self::TurnEnd { kept_going } => *kept_going,
            Self::ToolCall => true,
            Self::StageActive | Self::PlanSent | Self::ApprovalSent | Self::FollowBase(_) => false,
        }
    }
}

/// The state of the approval that follows the latest `spec-change` view in its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Approval {
    /// No approval follows the view, or none was sent.
    #[default]
    Unsent,
    Open,
    Approved,
    Rejected,
}

/// What the guards read without judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts<'a> {
    /// Where the specification stands on its way through the spec gate.
    pub gate: Gate,
    /// What Yard Log's plans say.
    pub plans: Plans,
    /// The Assembly whose Yard Log holds the action; none where Yard Log is plain.
    pub assembly: Option<&'a Assembly>,
    /// A rebase or a merge that brings the Assembly's base into its branch, stopped in the tree;
    /// none where neither is, where the one stopped brings no base, or where no rule asks.
    pub stopped: Option<Stop<'a>>,
}

/// A rebase or a merge of an Assembly's base stopped in its tree, as the guards read it: the paths
/// git holds as unmerged, which an edit under `spec/` may change, and the paths a commit that
/// continues it may hold under `spec/`: those, and the paths of the commit a rebase replays, which
/// git holds as merged once their resolution is staged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop<'a> {
    pub unmerged: &'a [String],
    pub continued: &'a [String],
}

/// Where the specification stands on its way through the spec gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gate {
    /// Whether `loft fmt --check` and `loft check --fail-on warning` pass; none where not asked.
    pub checks_pass: Option<bool>,
    /// Whether the latest `spec-change` view was recorded at the tree's state root, in Yard Log
    /// or in the write that holds the action.
    pub view_at_root: bool,
    /// The approval that follows that view.
    pub approval: Approval,
    /// Whether the latest plan the person approved pre-approves the specification's edits.
    pub preapproved: bool,
}

/// What Yard Log's plans say, for the agent that acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Plans {
    /// Whether a plan of Yard Log is approved.
    pub approved: bool,
    /// Whether a plan of the agent's waits for the person's decision.
    pub waiting: bool,
    /// Whether the agent was already warned of a build with no approved plan in its stage.
    pub warned_in_stage: bool,
}

/// A rule of the guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    CodeInSpec,
    SpecAndCodeInOneEdit,
    SpecAndCodeInOneCommit,
    SpecCommitDiffersFromTree,
    SpecCommitBeforeGate,
    ApprovalWithoutView,
    StageOrPlanInSpec,
    TurnEndInSpec,
    EditInPlan,
    BuildWithoutPlan,
    SpecOutsideSpecify,
    AssemblyPaused,
    FollowBaseMidTask,
    FollowBaseUnasked,
}

impl Rule {
    /// The rule's name, as a refusal, a warning and a `guard` event name it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CodeInSpec => "code-in-spec",
            Self::SpecAndCodeInOneEdit => "spec-and-code-in-one-edit",
            Self::SpecAndCodeInOneCommit => "spec-and-code-in-one-commit",
            Self::SpecCommitDiffersFromTree => "spec-commit-differs-from-tree",
            Self::SpecCommitBeforeGate => "spec-commit-before-gate",
            Self::ApprovalWithoutView => "approval-without-spec-change-view",
            Self::StageOrPlanInSpec => "stage-or-plan-in-spec",
            Self::TurnEndInSpec => "turn-end-in-spec",
            Self::EditInPlan => "edit-in-plan",
            Self::BuildWithoutPlan => "build-without-approved-plan",
            Self::SpecOutsideSpecify => "spec-outside-specify",
            Self::AssemblyPaused => "assembly-paused",
            Self::FollowBaseMidTask => "follow-base-mid-task",
            Self::FollowBaseUnasked => "follow-base-unasked",
        }
    }

    /// Whether the rule is hard; only the rule against code without an approved plan is soft.
    #[must_use]
    pub const fn hard(self) -> bool {
        !matches!(self, Self::BuildWithoutPlan)
    }

    /// Whether the rule refuses at every level the repository may choose: each of an Assembly's,
    /// which keep its `spec/` to Specify, hold it while the person paused it, and hold a rebase or
    /// a merge of its base.
    #[must_use]
    pub const fn always(self) -> bool {
        matches!(
            self,
            Self::SpecOutsideSpecify
                | Self::AssemblyPaused
                | Self::FollowBaseMidTask
                | Self::FollowBaseUnasked
        )
    }
}

/// An action that breaks a rule: the rule, the agent's mode, what is wrong and the steps that
/// let the action through, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breach {
    pub rule: Rule,
    pub mode: Mode,
    pub what: Cow<'static, str>,
    pub steps: Vec<String>,
}

impl Breach {
    /// The breach in words: its rule, its mode, what is wrong and the steps to take.
    #[must_use]
    pub fn message(&self) -> String {
        let mut text = format!(
            "Loft guard `{}` (mode `{}`): {}",
            self.rule.name(),
            self.mode.name(),
            self.what
        );
        if !self.steps.is_empty() {
            text.push_str(" Next:");
            for (number, step) in self.steps.iter().enumerate() {
                let _ = write!(text, " {}. {step}", number + 1);
            }
        }
        text
    }
}

/// The rule that `action`, started by an agent in `mode`, breaks under `facts`, where it breaks
/// one: the rules are asked in a fixed order and the first broken one is the breach. A tool call
/// of an Assembly the person paused breaks its pause before any other rule.
#[must_use]
pub fn judge(mode: Mode, action: &Action, facts: Facts) -> Option<Breach> {
    let breach = |rule, what: &'static str, steps| Breach {
        rule,
        mode,
        what: what.into(),
        steps,
    };
    if action.held_by_pause()
        && let Some(breach) = paused::paused(mode, facts.assembly)
    {
        return Some(breach);
    }
    match action {
        Action::ToolCall => None,
        Action::FollowBase(follow) => following::follow(mode, follow, facts.assembly),
        Action::Edit(files) => edit(mode, files, facts),
        Action::Commit {
            files,
            left_behind,
            ignored,
        } => commit(mode, files, left_behind, ignored, facts),
        Action::TurnEnd { kept_going } => (mode == Mode::Spec
            && !kept_going
            && !matches!(facts.gate.approval, Approval::Open | Approval::Approved)
            && !facts.gate.preapproved)
            .then(|| {
                breach(
                    Rule::TurnEndInSpec,
                    "the turn would end in `spec` with no approval of the specification sent.",
                    gate(facts.gate, false),
                )
            }),
        Action::StageActive | Action::PlanSent => (mode == Mode::Spec).then(|| {
            breach(
                Rule::StageOrPlanInSpec,
                "a stage is made active or a plan sent before the specification passes its gate.",
                gate(facts.gate, true),
            )
        }),
        Action::ApprovalSent => (mode == Mode::Spec && !facts.gate.view_at_root).then(|| {
            breach(
                Rule::ApprovalWithoutView,
                "an approval is sent with no `spec-change` view recorded at the tree's state root.",
                vec![VIEW.to_owned()],
            )
        }),
    }
}

const CHECKS: &str = "Make `loft fmt --check` and `loft check --fail-on warning` pass.";
const VIEW: &str = "Record a `spec-change` view of the specification as it now stands.";
const COMMIT: &str = "Commit the files under `spec/` alone.";

/// The steps of the spec gate still to take, in order, with the commit of `spec/` last where
/// `commit` says so.
fn gate(facts: Gate, commit: bool) -> Vec<String> {
    let mut steps = Vec::new();
    if facts.checks_pass != Some(true) {
        steps.push(CHECKS.to_owned());
    }
    if !facts.view_at_root {
        steps.push(VIEW.to_owned());
    }
    if !facts.preapproved {
        match facts.approval {
            Approval::Approved if facts.view_at_root => {}
            Approval::Open if facts.view_at_root => {
                steps.push("Wait for the person's decision on the approval that follows the view.".to_owned());
            }
            Approval::Rejected if facts.view_at_root => steps.push(
                "Change the specification as the rejection or the return asks, record a new view and send a new approval.".to_owned(),
            ),
            _ => steps.push("Send an approval placed directly after the view, and wait for the person's decision.".to_owned()),
        }
    }
    if commit {
        steps.push(COMMIT.to_owned());
    }
    steps
}

fn edit(mode: Mode, files: &[File], facts: Facts) -> Option<Breach> {
    let breach = |rule, what: &'static str, steps| Breach {
        rule,
        mode,
        what: what.into(),
        steps,
    };
    let places: Vec<Place> = files.iter().map(File::place).collect();
    let spec = places.contains(&Place::Spec);
    let elsewhere = places.contains(&Place::Elsewhere);
    if spec && let Some(breach) = specify::edit(mode, files, facts) {
        return Some(breach);
    }
    if spec && elsewhere {
        return Some(breach(
            Rule::SpecAndCodeInOneEdit,
            "one edit changes files under `spec/` and files elsewhere in the tree.",
            vec![
                "Edit the files under `spec/` in an edit of their own.".to_owned(),
                "Edit the other files in another edit.".to_owned(),
            ],
        ));
    }
    match mode {
        Mode::Spec if elsewhere && !specify::unmerged_elsewhere(files, facts) => Some(breach(
            Rule::CodeInSpec,
            "a file outside `spec/` is edited before the specification passes its gate.",
            gate(facts.gate, true),
        )),
        Mode::Plan
            if spec
                || files
                    .iter()
                    .any(|file| file.place() == Place::Elsewhere && !file.markdown()) =>
        {
            let step = if facts.plans.waiting {
                "Wait for the person's decision on the plan you sent."
            } else {
                "Send your plan for the person's decision."
            };
            Some(breach(
                Rule::EditInPlan,
                "a file of the tree is edited while planning.",
                vec![step.to_owned()],
            ))
        }
        Mode::Build if elsewhere && !facts.plans.approved && !facts.plans.warned_in_stage => {
            Some(breach(
                Rule::BuildWithoutPlan,
                "the build has no approved plan.",
                vec!["Send a plan of the build for the person's approval.".to_owned()],
            ))
        }
        _ => None,
    }
}

fn commit(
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
    if let Some(breach) = specify::outside_specify(mode, facts) {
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
    open.then(|| {
        breach(
            Rule::SpecCommitBeforeGate,
            "`spec/` is committed before the specification passes its gate.",
            gate(facts, false),
        )
    })
}
