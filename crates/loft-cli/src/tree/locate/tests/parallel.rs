//! Reconciliation with a fixed worker count, independent of the machine running the test.

use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use loftspec::inspect::trace::{
    self, Evidence, Found, Link, Test, TestFile, TestFiles, Trace, accept_stale, reconcile,
};
use loftspec::interop::convert::v1::{convert, export::Export};
use loftspec::model::hash::hash_document;

use super::super::{cache::with_workers, locate};

struct Files;

impl TestFiles for Files {
    fn read(&self, path: &str) -> TestFile {
        match path {
            "suite.rs" => TestFile::Text("fn first() {}\nfn second() {}".into()),
            "broken.py" => TestFile::Text("def target():\n    assert (1 ==\n1)\ntarget()\n".into()),
            "absent.rs" => TestFile::Missing,
            "folder.rs" => TestFile::Unreadable("it is not a regular file".into()),
            "binary.rs" => TestFile::NotText,
            "notes.txt" => TestFile::Text("word".into()),
            _ => panic!("unexpected read of {path}"),
        }
    }
}

fn mixed() -> Trace {
    let link = |key: &str, tests: &[(&str, &str)]| Link {
        node: key.parse().unwrap(),
        reviewed: None,
        evidence: Evidence::Tests(
            tests
                .iter()
                .map(|&(file, name)| Test::new(file, name))
                .collect(),
        ),
        position: None,
    };
    Trace {
        links: vec![
            link(
                "00000000-0000-4000-8000-000000000029",
                &[
                    ("folder.rs", "a"),
                    ("binary.rs", "b"),
                    ("absent.rs", "c"),
                    ("../outside.rs", "d"),
                    ("broken.py", "target"),
                    ("notes.txt", "word"),
                    ("suite.rs", "second"),
                ],
            ),
            link(
                "00000000-0000-4000-8000-00000000002a",
                &[("suite.rs", "first")],
            ),
        ],
    }
}

#[test]
fn parallel_parsing_keeps_findings_in_order_and_parses_each_source_once() {
    let export = Export::from_json(include_str!(
        "../../../../../../testdata/v1/reading-list/loft-authored-state.json"
    ))
    .unwrap();
    let document = convert(&export).unwrap().document;
    let hashes = hash_document(&document).unwrap();
    let run = |workers| {
        let mut trace = mixed();
        let calls = Mutex::new(BTreeMap::new());
        let started = Condvar::new();
        let files = with_workers(Files, &trace, workers, |path, text| {
            let mut counts = calls.lock().unwrap();
            *counts.entry(path.to_owned()).or_insert(0) += 1;
            if workers > 1 {
                // Both calls must be in flight. The timeout only prevents a serial regression
                // from blocking the suite forever.
                started.notify_all();
                let (counts, _) = started
                    .wait_timeout_while(counts, Duration::from_secs(10), |counts| counts.len() < 2)
                    .unwrap();
                assert_eq!(counts.len(), 2, "only one locator call started");
            } else {
                drop(counts);
            }
            locate(path, text)
        });
        if workers > 1 {
            assert_eq!(calls.lock().unwrap().len(), 2);
        }
        let accepted = accept_stale(&mut trace, &document, &hashes, &files);
        assert_eq!(accepted, [trace.links[1].node]);
        let result = reconcile(&document, &hashes, &trace, &files);
        assert!(matches!(result.found[0][4], Found::Unparsed(_)));
        assert!(matches!(result.found[0][5], Found::Word(_)));
        assert!(matches!(result.found[0][6], Found::Located { .. }));
        let missing: Vec<_> = result
            .findings
            .iter()
            .filter(|finding| finding.rule == trace::TraceRule::Tr004)
            .map(|finding| finding.test.as_ref().unwrap().file.as_str())
            .collect();
        assert_eq!(
            missing,
            ["folder.rs", "binary.rs", "absent.rs", "../outside.rs"]
        );
        assert_eq!(
            *calls.lock().unwrap(),
            BTreeMap::from([("broken.py".to_owned(), 1), ("suite.rs".to_owned(), 1)])
        );
        (result, trace::write(&trace, &document))
    };
    assert_eq!(run(1), run(4));
}

#[test]
fn a_single_rust_file_is_parsed_only_when_asked_for() {
    struct NoPrefetch;
    impl TestFiles for NoPrefetch {
        fn read(&self, path: &str) -> TestFile {
            panic!("unexpected prefetch of {path}");
        }
    }

    let mut trace = mixed();
    trace.links.remove(0);
    let files = with_workers(NoPrefetch, &trace, 4, locate);
    let parsed = files.tests("suite.rs", "fn first() {}").unwrap();
    assert_eq!(parsed.tests[0].name, "first");
}

#[test]
fn a_rust_file_changed_after_parsing_is_located_from_its_new_text() {
    let files = with_workers(Files, &mixed(), 2, locate);
    let source = "fn changed() {}";
    let parsed = files.tests("suite.rs", source).unwrap();
    assert_eq!(parsed.tests[0].name, "changed");
    assert_eq!(parsed.tests[0].source, source);
}
