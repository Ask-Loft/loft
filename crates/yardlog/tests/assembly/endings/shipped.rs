//! What a shipped Assembly took, as Yard Client keeps a record of it: its key, name and size, its
//! reach (the Features, Requirements and criteria its approved spec diff touches, the parts of the
//! code its cycles' commits changed and its tasks of Build done), its days from start to merge, its
//! time at work, its cycles and its tokens. A dropped Assembly, and one with no recorded merge, has
//! none.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::figures::figures;
use yardlog::assembly::sizing::shipped::{Shipped, days, part, shipped};
use yardlog::assembly::standing::{State, standing};
use yardlog::record::assembly::{Commit, FileChange, Merged};
use yardlog::record::body::Verdict;
use yardlog::record::datum::Datum;
use yardlog::record::intent::{Reach, Size};
use yardlog::session::usage::Counts;
use yardlog::write::ship::{Pull, drop, pull};
use yardlog::write::{Context, Facts};

use super::{approved, pull as forge};
use crate::assembly::{decide, facts, gated, move_to, prove, send, started, view};
use crate::common::{at, context, inputs, main_agent, recorded};

/// The seconds of a day.
const DAY: u64 = 86_400;

/// A Feature, two Requirements of it and a criterion, as a spec diff's report names them.
const FEATURE: &str = "01a1646f-0000-7000-8000-000000000001";
const FIRST: &str = "01a1646f-0000-7000-8000-000000000002";
const SECOND: &str = "01a1646f-0000-7000-8000-000000000005";
const HOLDS: &str = "01a1646f-0000-7000-8000-000000000003";

/// The report of a `spec-change` view whose change adds the Feature and a criterion of it,
/// changes one Requirement and removes the other.
fn report() -> Datum {
    let entry = |key: &str, kind: &str| json!({"key": key, "kind": kind, "name": kind});
    let drawn = |key: &str, parent: &str| json!({"key": key, "parent": parent});
    Datum::from(&json!({
        "status": {"base": {
            "added": [entry(FEATURE, "feature"), entry(HOLDS, "criterion")],
            "changed": [entry(FIRST, "requirement")],
            "removed": [entry(SECOND, "requirement")],
        }},
        "graph": {"nodes": [drawn(FIRST, FEATURE), drawn(SECOND, FEATURE), drawn(HOLDS, FIRST)]}
    }))
}

/// Tokens of `input` input tokens and no other, as the sessions' totals files count them.
fn counted(input: u64) -> Counts {
    Counts::read(&json!({"input": input, "cacheRead": 0, "cacheWrite": 0, "output": 0}))
}

/// A commit that changed the files `paths`.
fn commit(hash: &str, paths: &[&str]) -> Commit {
    Commit {
        hash: hash.to_owned(),
        subject: format!("Commit {hash}"),
        author: "Ada <ada@example.com>".to_owned(),
        at: at(1),
        files: (paths.iter())
            .map(|path| FileChange {
                path: (*path).to_owned(),
                added: 1,
                removed: 0,
            })
            .collect(),
    }
}

/// The facts of a write that ends a cycle in which `commits` were made.
fn committed(commits: Vec<Commit>) -> Facts {
    Facts { commits, ..facts() }
}

/// Writes `batch` as the main agent at `seconds` with `facts`, sending it where `send`, each
/// `loft` block of it recording the report `report`.
fn written(log: &mut YardLog, batch: &Value, seconds: u64, send: bool, facts: &Facts) {
    let inputs = inputs(batch);
    let reports = (inputs.iter())
        .map(|input| (input.id.clone(), Ok((recorded().0, report()))))
        .collect();
    let context = Context {
        send,
        ..context(&main_agent(), seconds)
    };
    yardlog::write::write_with(log, &inputs, &context, &reports, facts)
        .unwrap_or_else(|refusal| panic!("{refusal}: {refusal:?}"));
}

/// A task `id` of the stage `stage` in the state `progress`, serving the Feature.
fn task(id: &str, stage: &str, progress: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": stage, "title": id, "state": progress,
           "serves": [FEATURE]})
}

/// An Assembly at Ship whose ship request the person approved: its intent is `intent`, its spec
/// diff's view records [`report`], a task of Order and two of Build were done and one of Build was
/// dropped, and its cycles made commits that change code, the specification and Yard Log.
fn to_ship(intent: &Value) -> YardLog {
    let mut log = started();
    send(
        &mut log,
        &json!([intent, task("survey", "order", "done")]),
        1,
    );
    let ordered = committed(vec![commit(
        "a1",
        &["crates/shelf/src/lib.rs", "spec/shelf.yaml"],
    )]);
    decide(&mut log, "intent-agreed", Verdict::Approved, 2, &ordered);
    move_to(&mut log, "order", "specify", 3);
    let mut spec = gated("spec-approved", "specify", "spec-approved", "Agreed.");
    spec["answers"] = json!([{"to": 1, "metBy": [FEATURE]}]);
    written(
        &mut log,
        &json!([view("spec-view", "specify"), spec]),
        4,
        true,
        &facts(),
    );
    decide(&mut log, "spec-approved", Verdict::Approved, 5, &facts());
    move_to(&mut log, "specify", "build", 6);
    let plan = gated("plan-approved", "build", "plan-approved", "Agreed.");
    let mut tasks = ["work", "rack", "spare"].map(|id| task(id, "build", "open"));
    if intent.get("split").is_some() {
        // The plan of a main Assembly holds a task for each sub-assembly of its split.
        tasks[0]["subAssembly"] = json!(1);
    }
    send(&mut log, &json!([plan, tasks[0], tasks[1], tasks[2]]), 7);
    decide(&mut log, "plan-approved", Verdict::Approved, 8, &facts());
    let mut spare = task("spare", "build", "dropped");
    spare["reason"] = json!("One rack is enough.");
    let built = json!([{"id": "build", "kind": "stage", "title": "build", "status": "done"},
                       {"id": "qa", "kind": "stage", "title": "qa", "status": "active"},
                       task("work", "build", "done"), task("rack", "build", "done"), spare]);
    let paths = [
        "crates/shelf/tests/shelf.rs",
        "Cargo.toml",
        "Cargo.lock",
        ".yard/feat/shelf/yardlog.yaml",
        "docs/guide.md",
        "docs/intro.md",
    ];
    written(
        &mut log,
        &built,
        9,
        false,
        &committed(vec![commit("b1", &paths)]),
    );
    prove(&mut log, 9);
    let request = gated("ship-request", "ship", "ship-approved", "Ready.");
    send(&mut log, &json!([request]), 10);
    decide(&mut log, "ship-request", Verdict::Approved, 11, &facts());
    move_to(&mut log, "qa", "ship", 12);
    log
}

/// [`to_ship`] with the intent of one aim, merged by the forge at `merged_at`, the pull request's
/// record made at `seconds` with a commit that changed `crates/page`.
fn merged(intent: &Value, merged_at: Option<u64>, seconds: u64) -> YardLog {
    let mut log = to_ship(intent);
    let merge = Pull {
        merge: Some(("m1".to_owned(), merged_at.map(at))),
        ..forge("merged", seconds)
    };
    let shipping = committed(vec![commit("c1", &["crates/page/app.js"])]);
    pull(&mut log, &merge, &shipping).unwrap();
    log
}

/// The intent of the Assembly the tests ship: one aim, of size L from its reach.
fn intent() -> Value {
    gated(
        "intent-agreed",
        "order",
        "intent-agreed",
        "Books lie on the floor.",
    )
}

#[test]
fn a_shipped_assembly_s_record_holds_its_key_name_size_reach_days_time_at_work_cycles_and_tokens() {
    let log = merged(&intent(), Some(2 * DAY + 30), 2 * DAY + 60);
    let record = shipped(&log, counted(12_345)).unwrap();
    let cycles = &log.assembly().unwrap().cycles;
    let at_work: u64 = (figures(&log, at(2 * DAY + 60), None).iter())
        .map(|cycle| cycle.at_work)
        .sum();
    assert_eq!(
        record,
        Shipped {
            key: log.root.key,
            name: "A shelf for books".to_owned(),
            size: Some(Size::Large),
            reach: Reach {
                features: 1,
                requirements: 2,
                criteria: Some(1),
                parts: 4,
                tasks: 2,
            },
            days: 3,
            at_work,
            cycles: u32::try_from(cycles.len()).unwrap(),
            tokens: 12_345,
            counts: Some(counted(12_345)),
            main: false,
            started_at: at(0),
            merged_at: at(2 * DAY + 30),
        }
    );
    assert_eq!(cycles.len(), 5, "Order, Specify, Build, QA and Ship");
    assert!(at_work > 0, "{record:?}");
}

#[test]
fn a_record_reads_back_as_it_was_written_with_the_repository_it_names() {
    let log = merged(&intent(), None, 90);
    let record = shipped(&log, counted(7)).unwrap();
    let bytes = record.record("/work/shelf/.git");
    let text = String::from_utf8(bytes.clone()).unwrap();
    for field in [
        "\"key\"",
        "\"name\"",
        "\"size\"",
        "\"reach\"",
        "\"days\"",
        "\"atWork\"",
        "\"cycles\"",
        "\"tokens\"",
        "\"counts\"",
        "\"main\"",
        "\"repository\"",
        "\"startedAt\"",
        "\"mergedAt\"",
    ] {
        assert!(text.contains(field), "{field}: {text}");
    }
    let (read, repository) = Shipped::read_record(&bytes).unwrap();
    assert_eq!((read, repository.as_str()), (record, "/work/shelf/.git"));
    assert_eq!(Shipped::read_record(b"{\"key\": \"not a key\"}"), None);
    assert_eq!(Shipped::read_record(b"not JSON"), None);
}

#[test]
fn a_record_an_earlier_loft_kept_without_criteria_reads_as_a_reach_that_holds_none() {
    let record = shipped(&merged(&intent(), None, 90), counted(7)).unwrap();
    let mut kept: Value = serde_json::from_slice(&record.record("/work/shelf/.git")).unwrap();
    assert_eq!(kept["reach"]["criteria"], 1, "{kept}");
    kept["reach"].as_object_mut().unwrap().remove("criteria");
    let (read, _) = Shipped::read_record(&serde_json::to_vec(&kept).unwrap()).unwrap();
    let none = Reach {
        criteria: None,
        ..record.reach
    };
    assert_eq!(read.reach, none);
    let again: Value = serde_json::from_slice(&read.record("/work/shelf/.git")).unwrap();
    assert_eq!(again["reach"].get("criteria"), None, "{again}");
}

#[test]
fn a_record_an_earlier_loft_kept_without_counts_reads_with_its_total_and_no_counts() {
    let record = shipped(&merged(&intent(), None, 90), counted(7)).unwrap();
    let mut kept: Value = serde_json::from_slice(&record.record("/work/shelf/.git")).unwrap();
    assert_eq!(
        kept["counts"],
        json!({"input": 7, "cacheRead": 0, "cacheWrite": 0, "output": 0}),
        "{kept}"
    );
    kept.as_object_mut().unwrap().remove("counts");
    let (read, _) = Shipped::read_record(&serde_json::to_vec(&kept).unwrap()).unwrap();
    assert_eq!((read.tokens, read.counts), (7, None));
    let again: Value = serde_json::from_slice(&read.record("/work/shelf/.git")).unwrap();
    assert_eq!(again.get("counts"), None, "{again}");
}

#[test]
fn the_features_requirements_and_criteria_of_the_reach_are_those_its_approved_spec_diff_touches() {
    let reach = shipped(&merged(&intent(), None, 90), counted(0))
        .unwrap()
        .reach;
    // The Feature and the criterion added; one Requirement changed and one removed.
    let touched = (reach.features, reach.requirements, reach.criteria);
    assert_eq!(touched, (1, 2, Some(1)));
    // An Assembly whose spec diff the person approved over an empty report touches none.
    let mut log = approved();
    pull(
        &mut log,
        &Pull {
            merge: Some(("m1".to_owned(), None)),
            ..forge("merged", 20)
        },
        &facts(),
    )
    .unwrap();
    let reach = shipped(&log, counted(0)).unwrap().reach;
    let touched = (reach.features, reach.requirements, reach.criteria);
    assert_eq!(touched, (0, 0, Some(0)));
}

#[test]
fn the_parts_of_the_reach_are_those_the_commits_of_its_cycles_changed() {
    // `crates/shelf` twice, the top of the tree for `Cargo.toml` and `Cargo.lock`, `docs` for
    // `docs/guide.md` and `docs/intro.md`, and `crates/page`, through the cycles of Order, Build
    // and Ship; `spec/` and `.yard/` are no part.
    let reach = shipped(&merged(&intent(), None, 90), counted(0))
        .unwrap()
        .reach;
    assert_eq!(reach.parts, 4);
}

#[test]
fn a_file_two_or_more_folders_deep_lies_in_the_part_its_path_s_first_two_segments_name() {
    for path in [
        "crates/loft-cli/Cargo.toml",
        "crates/loft-cli/src/main.rs",
        "crates/loft-cli/src/yard/commands/assembly/size.rs",
    ] {
        assert_eq!(part(path), Some("crates/loft-cli"), "{path}");
    }
    assert_eq!(part("crates/loftspec/src/lib.rs"), Some("crates/loftspec"));
    assert_eq!(
        part("docs/contributing/review.md"),
        Some("docs/contributing")
    );
}

#[test]
fn every_file_directly_in_one_folder_at_the_top_lies_in_one_part_named_by_that_folder() {
    for path in [
        "schemas/loft-check.json",
        "schemas/loft-yard-read.json",
        "schemas/README.md",
    ] {
        assert_eq!(part(path), Some("schemas"), "{path}");
    }
    // A file directly in `crates` lies in `crates`, apart from the parts of the folders it holds.
    assert_eq!(part("crates/loft-cli"), Some("crates"));
    assert_eq!(part("docs/guide.md"), Some("docs"));
}

#[test]
fn every_file_at_the_top_of_the_tree_lies_in_one_part_together_that_no_folder_s_part_is() {
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "loft.trace.yaml",
        "README.md",
        "spec",
    ] {
        assert_eq!(part(path), Some("/"), "{path}");
    }
    // No folder is named `/`, so no file in a folder lies in the top's part, not even one in a
    // folder named as a file at the top.
    for path in ["Cargo.toml/a.rs", "README.md/a/b.rs", "top/a.rs", "_/a.rs"] {
        assert_ne!(part(path), Some("/"), "{path}");
    }
}

#[test]
fn a_file_under_spec_or_yard_lies_in_no_part() {
    for path in [
        "spec/loftspec.yaml",
        "spec/products/shelf.yaml",
        ".yard/feat/shelf/yardlog.yaml",
        ".yard/develop/yardlog.yaml",
        "",
    ] {
        assert_eq!(part(path), None, "{path}");
    }
    // A folder whose name only begins as theirs holds parts as any other.
    assert_eq!(part("specs/shelf.yaml"), Some("specs"));
    assert_eq!(part(".yardstick/feat/a.rs"), Some(".yardstick/feat"));
}

#[test]
fn the_tasks_of_the_reach_are_the_tasks_of_build_that_were_done() {
    // `work` and `rack` were done at Build; `spare` was dropped there, and `survey` was done at
    // Order.
    let reach = shipped(&merged(&intent(), None, 90), counted(0))
        .unwrap()
        .reach;
    assert_eq!(reach.tasks, 2);
}

#[test]
fn days_from_start_to_merge_are_the_calendar_days_from_the_start_s_act_to_the_merge_rounded_up() {
    assert_eq!(days(at(0), at(0)), 0);
    assert_eq!(days(at(0), at(1)), 1);
    assert_eq!(days(at(0), at(DAY)), 1);
    assert_eq!(days(at(0), at(DAY + 1)), 2);
    assert_eq!(days(at(DAY), at(0)), 0, "a merge dated before the start");
    // The forge's time of the merge counts where the record gives it, else the record's own.
    let by_forge = shipped(&merged(&intent(), Some(3 * DAY + 1), 5 * DAY), counted(0)).unwrap();
    assert_eq!((by_forge.days, by_forge.merged_at), (4, at(3 * DAY + 1)));
    let by_record = shipped(&merged(&intent(), None, 5 * DAY), counted(0)).unwrap();
    assert_eq!((by_record.days, by_record.merged_at), (5, at(5 * DAY)));
}

#[test]
fn a_dropped_assembly_or_one_shipped_with_no_recorded_merge_has_no_record() {
    let mut log = to_ship(&intent());
    // Read as shipped only since its base branch holds its Yard Log: its merge is not known.
    assert_eq!(standing(&log, true).unwrap().state, State::Shipped);
    assert_eq!(shipped(&log, counted(0)), None);
    drop(&mut log, "Not needed.", (main_agent(), at(20)), &facts()).unwrap();
    // A merge of two copies may bring a merge beside the drop; the drop is final.
    let act = log.root.closed.clone().unwrap();
    log.root.assembly.as_mut().unwrap().merged = Some(Merged {
        act,
        commit: "m1".to_owned(),
        at: None,
        station: None,
    });
    assert_eq!(shipped(&log, counted(0)), None);
    assert_eq!(shipped(&started(), counted(0)), None, "at work");
    assert_eq!(
        shipped(&crate::common::planned(), counted(0)),
        None,
        "a plain Yard Log"
    );
}

#[test]
fn a_main_assembly_s_record_says_it_is_a_main_and_one_whose_intent_holds_no_split_does_not() {
    let mut main = intent();
    main["split"] = json!([{"name": "The shelf", "aims": [1], "size": "M",
                            "hiddenBy": "A flag keeps it off."}]);
    assert!(shipped(&merged(&main, None, 90), counted(0)).unwrap().main);
    assert!(
        !shipped(&merged(&intent(), None, 90), counted(0))
            .unwrap()
            .main
    );
}
