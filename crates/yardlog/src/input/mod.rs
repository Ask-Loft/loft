//! A batch as an agent writes it: a JSON list of blocks, each with its id, its kind and its
//! kind's fields. Reading a batch checks each block against its kind alone; the rules that
//! need Yard Log are applied when the batch is written.

mod answer;
mod assembly;
mod fields;
mod intent;
mod summary;

use serde_json::Value;

use crate::record::body::{
    Choice, Kind, Note, Plan, Question, Reason, Stage, Status, SubAssembly, Task, TaskState,
    TaskType, Tone, View,
};
use crate::record::keys::{Handle, Key};
use crate::record::line::GateId;

pub use answer::AnswerInput;
pub use assembly::{GapInput, IssueInput, Taker};
pub use fields::Fault;
use fields::Fields;
pub use intent::IntentInput;
pub use summary::{SummaryInput, split as split_summaries};

/// One block of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub id: Handle,
    /// The stage that holds it; none for a stage.
    pub stage: Option<Handle>,
    /// The block or stage a new one is placed after.
    pub after: Option<Handle>,
    pub request: Request,
}

/// An approval as a batch gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalInput {
    pub title: String,
    pub markdown: String,
    /// The gate of an Assembly it serves.
    pub gate: Option<GateId>,
    /// What an Assembly's intent holds beside its words.
    pub intent: IntentInput,
    /// How a spec diff answers the intent, in place of Markdown.
    pub answer: AnswerInput,
}

/// What a block of a batch asks to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Stage(Stage),
    Note(Note),
    Question {
        question: Question,
        /// What an issue of QA stands on, as the agent named it.
        issue: Option<IssueInput>,
        /// The commit of the Assembly's base whose move the question asks about.
        base_move: Option<String>,
        /// The gap in a sub-assembly's part the question raises in the main.
        gap: Option<GapInput>,
    },
    Approval(ApprovalInput),
    Decision {
        title: String,
        consequence: String,
        /// The question it settles, by its id.
        question: Option<Handle>,
        /// Who the agent says took it, in an Assembly.
        taken_by: Option<Taker>,
        /// The spec nodes it bears on, by their keys.
        bears_on: Vec<Key>,
    },
    Task {
        task: Task,
        /// The type it is given, where the batch names one; a task written again without one
        /// keeps its own.
        kind: Option<TaskType>,
        /// The issue it closes, by the question's id.
        closes: Option<Handle>,
        /// Whether `subAssembly` is given as `null`, so that the task names no sub-assembly; one
        /// written again without it keeps the one it names.
        clears_sub_assembly: bool,
    },
    Plan(Plan),
    Loft(LoftRequest),
}

impl Request {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Stage(_) => Kind::Stage,
            Self::Note(_) => Kind::Note,
            Self::Question { .. } => Kind::Question,
            Self::Approval(_) => Kind::Approval,
            Self::Decision { .. } => Kind::Decision,
            Self::Task { .. } => Kind::Task,
            Self::Plan(_) => Kind::Plan,
            Self::Loft(_) => Kind::Loft,
        }
    }
}

/// The `loft` view an agent asks to be recorded; `loft` computes its report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoftRequest {
    pub view: View,
    pub note: Option<String>,
    pub base: Option<String>,
    pub decision: Option<String>,
    pub reasons: Vec<Reason>,
}

/// Reads a batch.
///
/// # Errors
///
/// Every fault of every block, by the block's id, or its place where it has no usable id.
pub fn read_batch(batch: &Value) -> Result<Vec<Input>, Vec<Fault>> {
    let Value::Array(items) = batch else {
        return Err(vec![Fault {
            block: String::new(),
            field: String::new(),
            message: "a batch is a list of blocks".to_owned(),
        }]);
    };
    let mut inputs = Vec::new();
    let mut faults = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match read_block(item, index) {
            Ok(input) => inputs.push(input),
            Err(found) => faults.extend(found),
        }
    }
    if faults.is_empty() {
        Ok(inputs)
    } else {
        Err(faults)
    }
}

fn read_block(item: &Value, index: usize) -> Result<Input, Vec<Fault>> {
    let place = format!("#{}", index + 1);
    let Value::Object(map) = item else {
        return Err(vec![Fault {
            block: place,
            field: String::new(),
            message: "a block is a mapping".to_owned(),
        }]);
    };
    let named = map.get("id").and_then(Value::as_str).map(str::to_owned);
    let mut fields = Fields::new(map, named.unwrap_or(place));
    let id = fields.handle("id");
    if id.is_none() && !map.contains_key("id") {
        fields.fault("id", "is required");
    }
    let kind = if map.get("kind").and_then(Value::as_str) == Some("assembly") {
        fields.raw("kind");
        fields.fault("kind", fields::ASSEMBLY_SECTION);
        None
    } else {
        fields.word("kind", Kind::parse, &Kind::words())
    };
    if kind.is_none() && !map.contains_key("kind") {
        fields.fault("kind", "is required");
    }
    let after = fields.handle("after");
    let stage = match kind {
        Some(Kind::Stage) | None => None,
        Some(_) => {
            let stage = fields.handle("stage");
            if stage.is_none() && !map.contains_key("stage") {
                fields.fault(
                    "stage",
                    "is required: every block but a stage names its stage",
                );
            }
            stage
        }
    };
    let request = kind.map(|kind| request(kind, &mut fields));
    // A block of no known kind has no fields to check the others against.
    let faults = if kind.is_some() {
        fields.finish()
    } else {
        fields.into_faults()
    };
    match (id, request) {
        (Some(id), Some(request)) if faults.is_empty() => Ok(Input {
            id,
            stage,
            after,
            request,
        }),
        _ => Err(faults),
    }
}

fn request(kind: Kind, fields: &mut Fields<'_>) -> Request {
    match kind {
        Kind::Stage => Request::Stage(Stage {
            title: fields.text("title"),
            goal: fields.optional_text("goal"),
            status: fields
                .word("status", Status::parse, &Status::words())
                .unwrap_or(Status::Planned),
            station: fields.station("station"),
            checks: fields.texts("checks"),
        }),
        Kind::Note => Request::Note(Note {
            title: fields.optional_text("title"),
            markdown: fields.plain_markdown("markdown").unwrap_or_else(|| {
                fields.fault("markdown", "is required");
                String::new()
            }),
            tone: fields.word("tone", Tone::parse, &Tone::words()),
            folded: fields.flag("folded"),
        }),
        Kind::Question => asked(fields),
        Kind::Approval => Request::Approval(ApprovalInput {
            title: fields.text("title"),
            markdown: fields.markdown_unless_answered(),
            gate: fields.gate(),
            intent: fields.intent(),
            answer: fields.answer(),
        }),
        Kind::Decision => Request::Decision {
            title: fields.text("title"),
            consequence: fields.markdown("consequence"),
            question: fields.handle("question"),
            taken_by: fields.taker(),
            bears_on: fields.keys("bearsOn"),
        },
        Kind::Task => Request::Task {
            task: Task {
                assignee: fields.assignee(),
                title: fields.text("title"),
                detail: fields.optional_text("detail"),
                state: fields
                    .word("state", TaskState::parse, &TaskState::words())
                    .unwrap_or(TaskState::Open),
                reason: fields.optional_text("reason"),
                kind: TaskType::Regular,
                serves: fields.keys("serves"),
                closes: None,
                commit: None,
                sub_assembly: (fields.optional_number("subAssembly")).map(|number| SubAssembly {
                    number,
                    started: None,
                }),
            },
            kind: fields.word("type", TaskType::parse, &TaskType::words()),
            closes: fields.handle("closes"),
            clears_sub_assembly: fields.nulled("subAssembly"),
        },
        Kind::Plan => Request::Plan(Plan {
            title: fields.text("title"),
            markdown: fields.markdown("markdown"),
            path: fields.relative_path("path"),
            plan_mode: fields.flag("planMode"),
            preapproves_spec_edits: fields.flag("preapprovesSpecEdits"),
            gate: fields.gate(),
        }),
        Kind::Loft => Request::Loft(loft(fields)),
    }
}

/// A `question`: one that raises an issue, one that asks about a move of the base, one that raises
/// a gap, whose options the write gives, or one with options of its own.
fn asked(fields: &mut Fields<'_>) -> Request {
    let issue = fields.issue();
    let base_move = fields.base_move();
    let gap = fields.gap();
    let raised = [issue.is_some(), base_move.is_some(), gap.is_some()];
    if raised.iter().filter(|raised| **raised).count() > 1 {
        let field = if gap.is_some() { "gap" } else { "baseMove" };
        fields.fault(
            field,
            "a question raises an issue, asks about a move of the base or raises a gap, only one \
             of them",
        );
    }
    let question = match (&issue, &base_move, &gap) {
        (Some(_), _, _) => given_options(fields, ISSUE_OPTIONS, "an issue goes to one station"),
        (None, Some(_), _) => given_options(
            fields,
            BASE_MOVE_OPTIONS,
            "a base-move question takes one answer",
        ),
        (None, None, Some(_)) => given_options(fields, GAP_OPTIONS, "a gap takes one answer"),
        (None, None, None) => question(fields),
    };
    Request::Question {
        question,
        issue,
        base_move,
        gap,
    }
}

/// Why an issue names no options of its own.
const ISSUE_OPTIONS: &str =
    "an issue's options are QA and each station before it, which `loft` gives: write none";

/// Why a base-move question names no options of its own.
const BASE_MOVE_OPTIONS: &str = "a base-move question's options are to go on, to rebase, and to go \
     back to each station before the Assembly's, which `loft` gives: write none";

/// Why a gap names no options of its own.
const GAP_OPTIONS: &str = "a gap's options are to send the main back to Specify and to set the \
                           gap aside, which `loft` gives: write none";

/// A question whose options the write gives it, an issue's, a base-move question's or a gap's, so
/// it names none of its own, `refused` saying why, and takes one answer, `one` saying why.
fn given_options(fields: &mut Fields<'_>, refused: &str, one: &str) -> Question {
    if fields.raw("options").is_some() {
        fields.fault("options", refused);
    }
    if fields.flag("multiple") {
        fields.fault("multiple", one);
    }
    Question {
        prompt: fields.text("prompt"),
        header: fields.text("header"),
        context: fields.optional_text("context"),
        options: Vec::new(),
        multiple: false,
        own_words: fields.flag("ownWords"),
        roles: fields.texts("roles"),
        issue: None,
        base_move: None,
        gap: None,
    }
}

fn question(fields: &mut Fields<'_>) -> Question {
    let prompt = fields.text("prompt");
    let header = fields.text("header");
    let context = fields.optional_text("context");
    let multiple = fields.flag("multiple");
    let own_words = fields.flag("ownWords");
    let options = fields
        .list("options")
        .map(|items| {
            items
                .iter()
                .filter_map(|item| choice(fields, item))
                .collect()
        })
        .unwrap_or_default();
    let options: Vec<Choice> = options;
    if options.len() < 2 && !fields.has_fault_at("options") {
        fields.fault("options", "a question holds two or more options");
    }
    let mut labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
    labels.sort_unstable();
    if labels.windows(2).any(|pair| pair[0] == pair[1]) {
        fields.fault("options", "the options repeat a label");
    }
    if !multiple && options.iter().filter(|o| o.recommended).count() > 1 {
        fields.fault(
            "options",
            "a question that takes one option recommends at most one",
        );
    }
    Question {
        prompt,
        header,
        context,
        options,
        multiple,
        own_words,
        roles: fields.texts("roles"),
        issue: None,
        base_move: None,
        gap: None,
    }
}

fn choice(fields: &mut Fields<'_>, item: &Value) -> Option<Choice> {
    let Value::Object(map) = item else {
        fields.fault("options", "an option is a mapping with a label");
        return None;
    };
    let mut option = Fields::new(map, fields.block.clone());
    let label = option.text("label");
    let detail = option.optional_text("detail");
    let recommended = option.flag("recommended");
    let faults = option.finish();
    let clean = faults.is_empty();
    fields.adopt("options", faults);
    clean.then_some(Choice {
        label,
        detail,
        recommended,
    })
}

fn loft(fields: &mut Fields<'_>) -> LoftRequest {
    let view = fields.word("view", View::parse, &View::words());
    if view.is_none() && !fields.has_fault_at("view") {
        fields.fault("view", "is required");
    }
    let note = fields.plain_markdown("note");
    let base = fields.optional_text("base");
    let decision = fields.optional_text("decision");
    let reasons: Vec<Reason> = fields
        .list("reasons")
        .map(|items| {
            items
                .iter()
                .filter_map(|item| reason(fields, item))
                .collect()
        })
        .unwrap_or_default();
    let view = view.unwrap_or(View::SpecChange);
    if (view == View::Decision) != decision.is_some() {
        fields.fault(
            "decision",
            "a `decision` view names its decision, and no other view names one",
        );
    }
    if base.is_some() && !matches!(view, View::SpecChange | View::Trace | View::Findings) {
        fields.fault(
            "base",
            "only a `spec-change`, `trace` or `findings` view compares with a base revision",
        );
    }
    if !reasons.is_empty() && view != View::Findings {
        fields.fault("reasons", "only a `findings` view gives reasons");
    }
    LoftRequest {
        view,
        note,
        base,
        decision,
        reasons,
    }
}

fn reason(fields: &mut Fields<'_>, item: &Value) -> Option<Reason> {
    let Value::Object(map) = item else {
        fields.fault("reasons", "a reason is a mapping of rule, key and reason");
        return None;
    };
    let mut entry = Fields::new(map, fields.block.clone());
    let rule = entry.text("rule");
    let key = if let Some(value) = entry.raw("key") {
        entry.key("key", value)
    } else {
        entry.fault("key", "is required");
        None
    };
    let text = entry.text("reason");
    let faults = entry.finish();
    let clean = faults.is_empty();
    fields.adopt("reasons", faults);
    key.filter(|_| clean).map(|key| Reason {
        rule,
        key,
        reason: text,
    })
}

impl Fault {
    /// A fault in the field `field` of the block `input` writes.
    pub(crate) fn at(input: &Input, field: &str, message: impl Into<String>) -> Self {
        Self {
            block: input.id.to_string(),
            field: field.to_owned(),
            message: message.into(),
        }
    }
}
