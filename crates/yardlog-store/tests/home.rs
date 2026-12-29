//! What belongs to the machine and not to a branch, in `~/.yard/`: each file named as Yard
//! Client names it, written to a temporary file and renamed into place, the control token
//! readable only by the person's own account, a change that reads a file and writes it back
//! made one at a time, and the record of each Assembly that shipped, kept once and listed for its
//! repository alone.

use std::thread;

use serde_json::json;
use yardlog::assembly::sizing::shipped::Shipped;
use yardlog::record::intent::{Reach, Size};
use yardlog::{Agent, Lineage, Time, YardLogKey};
use yardlog_store::Held;
use yardlog_store::home::{Home, HomeFile};

use crate::common::{Failed, Scratch, Tree, write};

#[test]
fn each_file_of_the_machine_has_its_name_in_the_home_directory() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    let names = [
        (HomeFile::Server, "server.json"),
        (HomeFile::Trees, "trees.json"),
        (HomeFile::Sessions, "sessions.json"),
        (HomeFile::LastRead, "last-read.json"),
        (HomeFile::Comments, "comments.json"),
        (HomeFile::Continuations, "continuations.json"),
        (HomeFile::Delegates, "delegates.json"),
        (HomeFile::Token, "token"),
    ];
    for (file, name) in names {
        assert_eq!(home.path(file), scratch.0.join(".yard").join(name));
    }
    assert_eq!(
        home.events("session-a"),
        scratch.0.join(".yard/events/session-a.jsonl")
    );
}

#[test]
fn the_tests_inherit_no_yard_home_from_the_developer_s_environment() {
    let inherited = std::env::var_os("LOFT_YARD_HOME").unwrap_or_default();
    assert!(inherited.is_empty(), "{inherited:?}");
}

#[test]
fn the_home_directory_is_yard_in_the_person_s_home() {
    let Some(home) = Home::from_env() else {
        return;
    };
    assert_eq!(home.dir(), std::env::home_dir().unwrap().join(".yard"));
}

#[test]
fn a_file_is_written_whole_through_a_temporary_file_renamed_into_place() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    assert_eq!(home.read(HomeFile::Trees).unwrap(), None);
    home.write(HomeFile::Trees, b"{\"trees\":[]}\n").unwrap();
    home.write(HomeFile::Trees, b"{\"trees\":[\"/a\"]}\n")
        .unwrap();
    assert_eq!(
        home.read(HomeFile::Trees).unwrap().as_deref(),
        Some(&b"{\"trees\":[\"/a\"]}\n"[..])
    );
    let left: Vec<String> = scratch.snapshot().into_keys().collect();
    assert_eq!(left, [".yard/", ".yard/trees.json"]);
}

#[test]
fn a_file_that_cannot_be_renamed_into_place_leaves_no_temporary_file_and_the_old_file_as_it_was() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    // A directory where the file belongs: the rename into place fails.
    scratch.put(".yard/server.json/keep", "");
    assert!(home.write(HomeFile::Server, b"{}").is_err());
    let left: Vec<String> = scratch.snapshot().into_keys().collect();
    assert_eq!(
        left,
        [".yard/", ".yard/server.json/", ".yard/server.json/keep"]
    );
}

#[cfg(unix)]
#[test]
fn the_control_token_is_readable_only_by_the_person_s_own_account() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    home.write(HomeFile::Token, b"secret").unwrap();
    let mode = std::fs::metadata(home.path(HomeFile::Token))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// Adds one to the count in `sessions.json`.
fn count_up(home: &Home) {
    home.update(HomeFile::Sessions, |bytes| {
        let count: u32 = bytes.map_or(0, |bytes| {
            String::from_utf8(bytes).unwrap().parse().unwrap()
        });
        Some((count + 1).to_string().into_bytes())
    })
    .unwrap();
}

#[test]
fn changes_that_read_a_file_and_write_it_back_are_made_one_at_a_time() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    thread::scope(|scope| {
        for _ in 0..8 {
            let home = home.clone();
            scope.spawn(move || (0..5).for_each(|_| count_up(&home)));
        }
    });
    assert_eq!(
        home.read(HomeFile::Sessions).unwrap().as_deref(),
        Some(&b"40"[..])
    );
}

/// What an Assembly that merged `seconds` after the epoch took, its tokens `tokens`.
fn shipped(seconds: u64, tokens: u64) -> Shipped {
    let at = |seconds| Time::from_unix_seconds(seconds).unwrap();
    Shipped {
        key: YardLogKey::mint(),
        name: "A shelf for books".to_owned(),
        size: Some(Size::Medium),
        reach: Reach {
            features: 2,
            requirements: 7,
            criteria: Some(20),
            parts: 2,
            tasks: 6,
        },
        days: 3,
        at_work: 3_600,
        cycles: 5,
        tokens,
        counts: None,
        main: false,
        started_at: at(0),
        merged_at: at(seconds),
    }
}

#[test]
fn a_shipped_assembly_s_record_lies_under_shipped_by_its_key_naming_its_repository() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    let repository = scratch.0.join("shelf/.git");
    let record = shipped(200_000, 9_000);
    assert!(home.keep_shipped(&repository, &record).unwrap());
    let path = scratch.0.join(format!(".yard/shipped/{}.json", record.key));
    assert_eq!(home.shipped_dir(), scratch.0.join(".yard/shipped"));
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        kept["repository"],
        repository.display().to_string().as_str()
    );
    assert_eq!(kept["key"], record.key.to_string().as_str());
    for (field, value) in [
        ("name", json!("A shelf for books")),
        ("size", json!("M")),
        (
            "reach",
            json!({"features": 2, "requirements": 7, "criteria": 20, "parts": 2, "tasks": 6}),
        ),
        ("days", json!(3)),
        ("atWork", json!(3_600)),
        ("cycles", json!(5)),
        ("tokens", json!(9_000)),
        ("main", json!(false)),
    ] {
        assert_eq!(kept[field], value, "{field}");
    }
    assert_eq!(home.shipped(&repository).unwrap(), [record]);
}

#[test]
fn a_record_already_kept_for_an_assembly_is_left_as_it_is() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    let repository = scratch.0.join("shelf/.git");
    let first = shipped(200_000, 9_000);
    assert!(home.keep_shipped(&repository, &first).unwrap());
    let before = scratch.snapshot();
    let again = Shipped {
        tokens: 1,
        ..first.clone()
    };
    assert!(!home.keep_shipped(&repository, &again).unwrap());
    assert!(scratch.snapshot() == before, "a file changed");
    assert_eq!(home.shipped(&repository).unwrap(), [first]);
}

#[test]
fn the_records_of_a_repository_leave_out_those_of_another_and_those_that_do_not_read() {
    let scratch = Scratch::new();
    let home = Home::at(scratch.0.join(".yard"));
    let (ours, theirs) = (scratch.0.join("shelf/.git"), scratch.0.join("door/.git"));
    assert_eq!(home.shipped(&ours).unwrap(), [], "no record is kept yet");
    let later = shipped(300_000, 1);
    let earlier = shipped(200_000, 2);
    home.keep_shipped(&ours, &later).unwrap();
    home.keep_shipped(&ours, &earlier).unwrap();
    home.keep_shipped(&theirs, &shipped(100_000, 3)).unwrap();
    scratch.put(".yard/shipped/broken.json", "{\"key\": ");
    scratch.put(".yard/shipped/notes.txt", "not a record");
    assert_eq!(home.shipped(&ours).unwrap(), [earlier, later]);
    assert_eq!(home.shipped(&theirs).unwrap().len(), 1);
}

#[test]
fn a_log_the_store_reads_carries_the_chains_of_continuations_its_home_records() {
    let tree = Tree::new();
    write(
        &tree.store("feat/x"),
        &json!([{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]),
    );
    let home = Home::at(tree.scratch.0.join(".yard"));
    home.write(HomeFile::Continuations, br#"{"session-b": "session-a"}"#)
        .unwrap();
    let store = tree.store("feat/x").with_home(Some(home));
    let Held::Log(log) = store.read().unwrap() else {
        panic!("no Yard Log");
    };
    assert_eq!(log.lineage.first("claude-code", "session-b"), "session-a");
    let written = store
        .update(|log| {
            let log = log.unwrap();
            let first = log.lineage.first("claude-code", "session-b");
            Ok::<_, Failed>((log, first))
        })
        .unwrap();
    assert_eq!(written.value, "session-a");
    let Held::Log(alone) = tree.store("feat/x").with_home(None).read().unwrap() else {
        panic!("no Yard Log");
    };
    assert_eq!(alone.lineage, Lineage::default());
}

#[test]
fn a_log_the_store_reads_carries_the_launchers_its_home_links_delegates_to() {
    let tree = Tree::new();
    let batch = json!([{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]);
    write(&tree.store("feat/x"), &batch);
    let home = Home::at(tree.scratch.0.join(".yard"));
    let links = json!({"links": {"child": {"launcher": {"host": "codex", "session": "s1"}}}});
    home.write(HomeFile::Delegates, links.to_string().as_bytes())
        .unwrap();
    let store = tree.store("feat/x").with_home(Some(home));
    let Held::Log(log) = store.read().unwrap() else {
        panic!("no Yard Log");
    };
    let delegate = log.lineage.delegate(&Agent::main("child")).unwrap();
    assert_eq!(delegate.launcher, Some(Agent::main_in("codex", "s1")));
}
