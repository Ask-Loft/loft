//! The fields `yardlog/3` adds for an Assembly, as an agent writes them in a batch: a stage's
//! station and checks, a block's gate, a question's roles, issue, base move and gap, who took a
//! decision, and the spec nodes a task serves or a decision bears on. Whether they fit the Yard
//! Log written to is checked when the batch is written.

use serde_json::Value;

use super::fields::Fields;
use crate::record::body::words;
use crate::record::keys::{Handle, Key, RunKey};
use crate::record::line::{GateId, StationId};

/// What an issue of QA stands on, as the agent names it: a run by its key, a finding by its
/// `findings` view's id, or a review's finding in its own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueInput {
    Run(RunKey),
    Finding {
        view: Handle,
        rule: String,
        node: Option<Key>,
    },
    Review(String),
}

words! {
    /// Who the agent says took a decision; `loft` records which agent or person.
    Taker { Agent = "agent", Person = "person" }
}

impl Fields<'_> {
    pub(super) fn station(&mut self, name: &'static str) -> Option<StationId> {
        let handle = self.handle(name)?;
        StationId::parse(handle.as_str()).ok()
    }

    pub(super) fn gate(&mut self) -> Option<GateId> {
        let handle = self.handle("gate")?;
        GateId::parse(handle.as_str()).ok()
    }

    /// A list of texts, each given and not blank.
    pub(super) fn texts(&mut self, name: &'static str) -> Vec<String> {
        let Some(items) = self.list(name) else {
            return Vec::new();
        };
        let mut texts = Vec::new();
        for item in items {
            match item.as_str() {
                Some(text) if !text.trim().is_empty() => texts.push(text.to_owned()),
                _ => self.fault(name, "holds an item that is not text"),
            }
        }
        texts
    }

    /// A list of spec nodes' keys.
    pub(super) fn keys(&mut self, name: &'static str) -> Vec<Key> {
        let Some(items) = self.list(name) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| self.key(name, item))
            .collect()
    }

    /// The commit of the Assembly's base whose move a question asks about: one word, as git names
    /// a commit.
    pub(super) fn base_move(&mut self) -> Option<String> {
        let value = self.raw("baseMove")?;
        match value.as_str() {
            Some(commit) if !commit.is_empty() && !commit.contains(char::is_whitespace) => {
                Some(commit.to_owned())
            }
            _ => {
                self.fault("baseMove", "names a commit of the base, as git names it");
                None
            }
        }
    }

    pub(super) fn taker(&mut self) -> Option<Taker> {
        self.word("takenBy", Taker::parse, &Taker::words())
    }

    pub(super) fn issue(&mut self) -> Option<IssueInput> {
        let value = self.raw("issue")?;
        let Value::Object(map) = value else {
            self.fault(
                "issue",
                "is a mapping of `run`, of `view` and `rule`, or of `review`",
            );
            return None;
        };
        let mut entry = Fields::new(map, self.block.clone());
        let issue = if let Some(run) = entry.raw("run") {
            entry
                .key("run", run)
                .map(|key| IssueInput::Run(RunKey::new(key)))
        } else if map.contains_key("view") {
            let view = entry.handle("view");
            let rule = entry.text("rule");
            let node = entry.raw("node").and_then(|node| entry.key("node", node));
            view.map(|view| IssueInput::Finding { view, rule, node })
        } else {
            Some(IssueInput::Review(entry.text("review")))
        };
        let faults = entry.finish();
        let clean = faults.is_empty();
        self.adopt("issue", faults);
        issue.filter(|_| clean)
    }

    /// The gap a question raises in a main Assembly: the number of the sub-assembly whose Build
    /// found it, and the keys of the nodes of its part it stands on, none where it stands on none.
    pub(super) fn gap(&mut self) -> Option<GapInput> {
        let value = self.raw("gap")?;
        let Value::Object(map) = value else {
            self.fault("gap", "is a mapping of `subAssembly` and `nodes`");
            return None;
        };
        let mut entry = Fields::new(map, self.block.clone());
        let number = entry.optional_number("subAssembly");
        if number.is_none() && !entry.has_fault_at("subAssembly") {
            entry.fault(
                "subAssembly",
                "is required: the number of the sub-assembly whose Build found the gap",
            );
        }
        let nodes = entry.keys("nodes");
        let faults = entry.finish();
        let clean = faults.is_empty();
        self.adopt("gap", faults);
        number
            .map(|number| GapInput { number, nodes })
            .filter(|_| clean)
    }
}

/// A gap in a sub-assembly's part, as the agent names it in a question of the main: the
/// sub-assembly by its number in the split, and the nodes of its part the gap stands on, by their
/// keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapInput {
    pub number: u32,
    pub nodes: Vec<Key>,
}
