//! What a brief reminds its station of, since the conversation that starts from it may no longer
//! hold what the `assembly` skill says: to draw what the station sends the person, and at Build
//! and at QA what the page and the next station depend on.

use yardlog::record::line::{BUILD, QA, Station};

/// How the station writes what it sends the person.
const DRAW: &str = "Draw the states, the flows and the structure of what you send the person as \
                    Mermaid diagrams: `stateDiagram-v2`, `flowchart`, `sequenceDiagram`. Open \
                    with one or two sentences that say what they decide, and keep the words to \
                    what the diagrams do not show.";

/// What the page needs of Build's plan.
const SERVE: &str = "Name in each task's `serves` the criteria it builds, so that no criterion of \
                     the spec diff is left without a task of the plan.";

/// What QA needs of Build's tasks.
const FINISH: &str = "Make every task of the plan `done`, or drop it with its `reason`, before you \
                      make the `qa` stage active: QA does not start while one is left.";

/// What Ship needs of QA.
const DELIVER: &str = "Before you send the ship request, find how the project delivers a change, \
                       and write each step of it as an open task of the `ship` stage.";

/// What the ship request is refused without.
const PROVE: &str = "The ship request waits for the `checks` QA declares, at least one and each \
                     passing at its last run in this cycle of QA, for a `trace` view recorded in \
                     this cycle, and for every open issue. A run in an earlier cycle does not \
                     count: run each check again, in a stage whose `checks` list it.";

/// The section that reminds `station`.
pub(super) fn of(station: &Station) -> String {
    let own: &[&str] = match station.id.as_str() {
        BUILD => &[SERVE, FINISH],
        QA => &[PROVE, DELIVER],
        _ => &[],
    };
    let lines: Vec<String> = [DRAW]
        .iter()
        .chain(own)
        .map(|line| format!("- {line}"))
        .collect();
    format!("## As you work\n\n{}", lines.join("\n"))
}
