//! What `loft yard backfill` leaves out: a Yard Log that does not read or that a newer `loft`
//! wrote, a file or a version of one, and a version whose entry waits for another address. The
//! rest is put, the result names each with the reason, and the command exits 0.

use std::fs;

use serde_json::json;
use software_plant::yard_server::MOST_BYTES;

use super::{ADDRESS, backfill, said, waiting, written, written_on};
use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard};
use crate::yard::connected::mode::{connected, outbox, write_directly};

/// A tree of three Yard Logs: that of [`BRANCH`], one of a newer format and one whose root does not
/// read.
fn with_unread() -> Yard {
    let mut yard = Yard::new();
    for branch in ["feat/broken", "feat/newer", BRANCH] {
        written_on(&mut yard, branch);
    }
    yard.reformat("feat/newer", "yardlog/99");
    fs::write(yard.folder("feat/broken").join("yardlog.yaml"), "key: [\n").unwrap();
    yard
}

#[test]
fn a_yard_log_that_does_not_read_or_is_of_a_newer_format_is_left_out_whole_and_the_others_put() {
    let yard = with_unread();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &done["outcome"]), (Some(0), &json!("put")));
    assert_eq!((&done["yardLogs"], &done["put"]), (&json!(1), &json!(5)));
    assert_eq!(waiting(&yard), ["build", "git", "n1", "n2", "root"]);
    let left_out = done["leftOut"].as_array().unwrap();
    assert_eq!(left_out.len(), 2);
    for (left, branch, why) in [
        (
            &left_out[0],
            "feat/broken",
            ".yard/feat/broken/yardlog.yaml",
        ),
        (&left_out[1], "feat/newer", "yardlog/99"),
    ] {
        assert_eq!(left["branch"], branch);
        assert!(left["reason"].as_str().unwrap().contains(why), "{left}");
        assert_eq!(left.as_object().unwrap().len(), 2, "it is left out whole");
    }
}

#[test]
fn a_block_s_version_and_a_file_left_out_are_named_with_the_reason_and_the_rest_is_put() {
    let yard = written();
    let large = json!([{"id": "large", "kind": "note", "stage": "build",
                        "markdown": "x".repeat(MOST_BYTES)}]);
    write_directly(&yard, &large.to_string(), &[]);
    let tokens = yard.folder(BRANCH).join("tokens");
    fs::create_dir_all(&tokens).unwrap();
    fs::write(tokens.join("s1.yaml"), "session: s1\n").unwrap();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &done["put"]), (Some(0), &json!(5)));
    let left_out = done["leftOut"].as_array().unwrap();
    assert_eq!(left_out.len(), 2);
    let file = &left_out[0];
    assert_eq!(
        (&file["branch"], &file["file"], file.get("block")),
        (&json!(BRANCH), &json!("tokens/s1.yaml"), None)
    );
    assert!(file["reason"].as_str().unwrap().contains("lastEnded"));
    let block = json!({"branch": BRANCH, "block": "large",
                       "reason": "larger than a batch carries"});
    assert_eq!(left_out[1], block);
}

#[test]
fn a_version_whose_entry_waits_for_another_address_is_left_out_and_the_entry_stays() {
    let yard = written();
    backfill(&yard, &connected(ADDRESS));
    let before = snapshot(&outbox(&yard));
    let (code, done) = backfill(&yard, &connected("http://127.0.0.1:2"));
    assert_eq!(
        (code, &done["yardLogs"], &done["put"]),
        (Some(0), &json!(1), &json!(0))
    );
    assert_eq!(snapshot(&outbox(&yard)), before);
    let left_out = done["leftOut"].as_array().unwrap();
    assert_eq!(left_out.len(), 5);
    let passport = left_out.iter().find(|left| left["file"] == "yardlog.yaml");
    let reason = passport.unwrap()["reason"].as_str().unwrap();
    assert!(reason.contains(ADDRESS), "{reason}");
}

#[test]
fn a_person_reads_a_line_for_each_thing_left_out_and_no_control_character_from_a_name() {
    let yard = with_unread();
    let hostile = yard.folder("feat/\u{1b}[2J");
    fs::create_dir_all(&hostile).unwrap();
    fs::write(hostile.join("yardlog.yaml"), "key: [\n").unwrap();
    let tokens = yard.folder(BRANCH).join("tokens");
    fs::create_dir_all(&tokens).unwrap();
    fs::write(tokens.join("s1.yaml"), "session: s1\n").unwrap();
    let lines = said(&yard);
    let starts = [
        "Put 5 entries of 1 Yard Log into the outbox for ",
        r"Left out of feat/\u{1b}[2J: ",
        "Left out of feat/broken: ",
        "Left out of feat/newer: ",
        "Left out of feat/shelf, tokens/s1.yaml: ",
    ];
    assert_eq!(lines.len(), starts.len(), "{lines:?}");
    for (line, start) in lines.iter().zip(starts) {
        assert!(line.starts_with(start), "{line}");
        assert!(!line.contains('\u{1b}'), "{line:?}");
    }
}

#[test]
fn where_the_only_yard_log_does_not_read_a_person_is_told_so_and_not_that_there_is_none() {
    let mut yard = Yard::new();
    written_on(&mut yard, BRANCH);
    fs::write(yard.folder(BRANCH).join("yardlog.yaml"), "key: [\n").unwrap();
    let lines = said(&yard);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let put = "Put 0 entries of 0 Yard Logs into the outbox for ";
    assert!(lines[0].starts_with(put), "{lines:?}");
    let left = format!("Left out of {BRANCH}: ");
    assert!(lines[1].starts_with(&left), "{lines:?}");
}
