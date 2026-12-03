//! `AGENTS.md` stays within what Codex loads of a project's instructions. Codex reads at most
//! 32 KiB of them and drops the rest without a word, so a guide that grows past the budget loses
//! its last sections for every Codex session. Move a section an agent seldom needs into a file
//! under `docs/contributing/`, as the release steps are, rather than raise the budget.

use std::fs;

use crate::common::workspace;

/// The bytes of a project's instructions Codex loads.
const CODEX_INSTRUCTION_BUDGET: usize = 32 * 1024;

/// Why `text`, the agent guide, does not fit the budget, or nothing when it does.
fn over_budget(text: &str) -> Option<String> {
    (text.len() > CODEX_INSTRUCTION_BUDGET).then(|| {
        format!(
            "AGENTS.md holds {} bytes, over the {CODEX_INSTRUCTION_BUDGET} that Codex loads of a \
             project's instructions; move a section an agent seldom needs under \
             docs/contributing/",
            text.len()
        )
    })
}

#[test]
fn the_agent_guide_fits_the_bytes_codex_loads_of_it() {
    let text = fs::read_to_string(workspace().join("AGENTS.md")).expect("AGENTS.md reads");
    assert_eq!(over_budget(&text), None);
}

#[test]
fn a_guide_one_byte_over_the_budget_is_refused() {
    assert_eq!(over_budget(&"a".repeat(CODEX_INSTRUCTION_BUDGET)), None);
    let refusal = over_budget(&"a".repeat(CODEX_INSTRUCTION_BUDGET + 1)).expect("refused");
    assert!(refusal.contains("32768"));
}
