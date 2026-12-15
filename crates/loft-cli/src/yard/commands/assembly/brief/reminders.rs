//! What a brief reminds its station of, since the conversation that starts from it may no longer
//! hold what the `assembly` skill says: to draw what the station sends the person, and at Build
//! and at QA what the page and Ship depend on.

use yardlog::record::line::{BUILD, QA, Station};

/// How the station writes what it sends the person.
const DRAW: &str = "Draw the states, the flows and the structure of what you send the person as \
                    Mermaid diagrams: `stateDiagram-v2`, `flowchart`, `sequenceDiagram`. Open \
                    with one or two sentences that say what they decide, and keep the words to \
                    what the diagrams do not show.";

/// What the page needs of Build's plan.
const SERVE: &str = "Name in each task's `serves` the criteria it builds, so that no criterion of \
                     the spec diff is left without a task of the plan.";

/// What Ship needs of QA.
const DELIVER: &str = "Before you send the ship request, find how the project delivers a change, \
                       and write each step of it as an open task of the `ship` stage.";

/// The section that reminds `station`.
pub(super) fn of(station: &Station) -> String {
    let own = match station.id.as_str() {
        BUILD => Some(SERVE),
        QA => Some(DELIVER),
        _ => None,
    };
    let lines: Vec<String> = std::iter::once(DRAW)
        .chain(own)
        .map(|line| format!("- {line}"))
        .collect();
    format!("## As you work\n\n{}", lines.join("\n"))
}
