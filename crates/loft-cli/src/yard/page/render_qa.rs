//! QA as a read gives it (the Feature "Check the work at QA"): an issue with what closed it, and,
//! once the Assembly reached QA, each check declared there with its last run in QA's last cycle,
//! the issues still open and QA's proof. The proof is the last `trace` view of that cycle: each
//! criterion the branch adds or changes, and for a main Assembly each its whole approved spec diff
//! adds or changes, with the tests linked to it, the rules reported of it and whether it passes,
//! which it does with an unmarked test when no rule but [`NOTED`] is reported of it and every
//! check declared at QA passed on its last run in that cycle; the view keeps no test's outcome, so
//! the checks' runs stand for it. A cycle of QA with no `trace` view gives no proof, and says so.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use yardlog::assembly::parts;
use yardlog::assembly::qa::{self, Closure};
use yardlog::log::Block;
use yardlog::record::assembly::Cycle;
use yardlog::record::body::Body;
use yardlog::{Key, YardLog};

/// The rule that holds no criterion back: a literal of its name that none of its tests holds, which
/// a test may give by a helper or a constant.
const NOTED: &str = "TR-008";

/// What closed the issue `block` raises, where it is one and reads as closed.
pub fn closure(log: &YardLog, block: &Block) -> Option<Value> {
    Some(match qa::closure(log, block)? {
        Closure::Run(run) => json!({ "by": "run", "run": run.to_string() }),
        Closure::View(view) => json!({ "by": "view", "view": view.to_string() }),
        Closure::Task { task, commit } => {
            let mut closed = json!({ "by": "task", "task": task.to_string() });
            if let Some(commit) = commit {
                closed["commit"] = json!(commit);
            }
            closed
        }
    })
}

/// QA's checks, open issues and proof, where the Assembly whose Yard Log is `log` reached QA.
pub fn of(log: &YardLog) -> Option<Value> {
    let cycle = qa::last_cycle(log)?;
    let unpassed = qa::unpassed(log);
    let checks: Vec<Value> = (qa::declared(log).into_iter())
        .map(|check| {
            let mut fields = json!({ "check": check, "passed": !unpassed.contains(&check) });
            if let Some(run) = qa::last_run(log, check) {
                fields["run"] = json!(run.key.to_string());
            }
            fields
        })
        .collect();
    let checked = !checks.is_empty() && unpassed.is_empty();
    let open: Vec<Value> = (qa::open_issues(log).into_iter())
        .map(|issue| json!(issue.key.to_string()))
        .collect();
    Some(json!({
        "checks": checks,
        "openIssues": open,
        "proof": proof(log, cycle, checked),
    }))
}

/// QA's proof of its last cycle `cycle`, where `checked` says whether every check declared at QA
/// passed on its last run in that cycle.
fn proof(log: &YardLog, cycle: &Cycle, checked: bool) -> Value {
    let mut fields = Map::new();
    fields.insert("cycle".to_owned(), json!(cycle.key.to_string()));
    let report = qa::proof(log).and_then(|view| match &view.current().body {
        Body::Loft(loft) => Some((view, Value::from(&loft.report))),
        _ => None,
    });
    let Some((view, report)) = report else {
        fields.insert(
            "note".to_owned(),
            json!(
                "QA's last cycle recorded no `trace` view, so it gives no proof: record one once \
                 the checks pass"
            ),
        );
        return Value::Object(fields);
    };
    let covered = parts::criteria(log);
    let mut criteria = Vec::new();
    for (list, kind) in [("features", "feature"), ("interfaces", "interface")] {
        for owner in report[list].as_array().into_iter().flatten() {
            let recorded = owner["criteria"].as_array().into_iter().flatten();
            let included =
                recorded.filter(|criterion| changed(criterion) || covers(&covered, criterion));
            criteria.extend(included.map(|criterion| entry(kind, owner, criterion, checked)));
        }
    }
    fields.insert("view".to_owned(), json!(view.key.to_string()));
    let mut notes = Vec::new();
    if criteria.is_empty() {
        let base = report["base"].as_str().unwrap_or("its base");
        let none = format!(
            "The `trace` view records no added or changed criterion against `{base}`, so it has none to prove."
        );
        notes.push(none);
    } else {
        let passes = criteria.iter().all(|criterion| criterion["passes"] == true);
        fields.insert("passes".to_owned(), json!(passes));
    }
    if !report["interfaces"].is_array() {
        notes.push(
            "This view covers only Features. Record a new trace view to cover Interfaces."
                .to_owned(),
        );
    }
    if !notes.is_empty() {
        fields.insert("note".to_owned(), json!(notes.join(" ")));
    }
    fields.insert("criteria".to_owned(), Value::Array(criteria));
    Value::Object(fields)
}

/// Whether the branch adds or changes `criterion`, as its `trace` view recorded; a view that an
/// earlier `loft` recorded does not say, and each of its criteria counts.
fn changed(criterion: &Value) -> bool {
    criterion.get("change") != Some(&Value::Null)
}

/// Whether `criterion` is one of `covered`, the criteria a main Assembly's whole approved spec diff
/// adds or changes, which its proof covers as its own though the base now holds one as a
/// sub-assembly's merge brought it in (the Feature "Ship a split feature").
fn covers(covered: &BTreeSet<Key>, criterion: &Value) -> bool {
    (criterion["key"].as_str())
        .and_then(|key| Key::parse(key).ok())
        .is_some_and(|key| covered.contains(&key))
}

/// A criterion of the proof: its key, label, name and Feature or Interface, its tests and rules,
/// the reason it is linked `unverified`, where it is, and whether it passes.
fn entry(kind: &str, owner: &Value, criterion: &Value, checked: bool) -> Value {
    let list = |name: &str| criterion[name].as_array().cloned().unwrap_or_default();
    let (tests, rules) = (list("tests"), list("rules"));
    let held = rules.iter().any(|rule| rule != NOTED);
    // A view recorded before skip detection has no markers and keeps its verdict.
    let passes = checked && tests.iter().any(|test| test["onDemand"] != true) && !held;
    let mut fields = json!({
        "key": criterion["key"],
        "label": criterion["label"],
        "name": criterion["name"],
        (kind): owner["key"],
        "tests": tests,
        "rules": rules,
        "passes": passes,
    });
    if let Some(reason) = criterion["unverified"].as_str() {
        fields["unverified"] = json!(reason);
    }
    fields
}
