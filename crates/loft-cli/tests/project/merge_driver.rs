//! `loft merge-driver <base> <ours> <theirs> <path>` as git runs it (F-43): the merged file
//! written to `<ours>`, the exit code saying whether a conflict was written, and messages that
//! name `<path>` rather than git's temporary files.

use std::fs;
use std::process::Output;

use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use crate::common::{EPOCH, Scratch, schema, stderr, stdout};

const FEATURE: &str = "products/reading-list/sharing/share-a-list.yaml";

const SHALL: &str = "shall: \"publish a read-only link.\"";

/// The three temporary files git hands the driver, beside `spec/` as git writes them.
const INPUTS: [&str; 3] = [".merge_file_base", ".merge_file_ours", ".merge_file_theirs"];

/// A scratch tree, and the Feature file's text as base.
fn setup() -> (Scratch, String) {
    let scratch = Scratch::with_reading_list();
    let base = fs::read_to_string(scratch.file(FEATURE)).unwrap();
    (scratch, base)
}

fn edited(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?}");
    text.replacen(from, to, 1)
}

/// Writes the three inputs and runs the driver for `path`.
fn driver(scratch: &Scratch, inputs: [&str; 3], path: &str) -> Output {
    driver_with(scratch, inputs, path, &[])
}

/// Writes the three inputs and runs the driver for `path`, followed by `args`.
fn driver_with(
    scratch: &Scratch,
    [base, ours, theirs]: [&str; 3],
    path: &str,
    args: &[&str],
) -> Output {
    for (name, text) in INPUTS.iter().zip([base, ours, theirs]) {
        fs::write(scratch.0.join(name), text).unwrap();
    }
    let [base, ours, theirs] = INPUTS;
    let mut all = vec!["merge-driver", base, ours, theirs, path];
    all.extend(args);
    scratch.loft(&all)
}

/// The one JSON document a run printed, held to the `loft merge-driver` schema.
fn json_of(output: &Output) -> Value {
    schema::conforming(&output.stdout, crate::schema_json!("merge-driver"))
}

const JSON: [&str; 2] = ["--format", "json"];

fn ours(scratch: &Scratch) -> String {
    fs::read_to_string(scratch.0.join(INPUTS[1])).unwrap()
}

fn spec_path() -> String {
    format!("spec/{FEATURE}")
}

#[test]
fn a_clean_merge_is_written_to_ours_and_exits_0() {
    let (scratch, base) = setup();
    let ours_text = edited(&base, SHALL, "shall: \"publish a link.\"");
    let theirs_text = edited(&base, "refuse edits made", "refuse every edit made");
    let output = driver(&scratch, [&base, &ours_text, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert_eq!(stderr(&output), "");
    let merged = ours(&scratch);
    assert!(merged.contains("shall: \"publish a link.\""), "{merged}");
    assert!(merged.contains("refuse every edit made"), "{merged}");
}

#[test]
fn a_written_conflict_exits_1_naming_the_path() {
    let (scratch, base) = setup();
    let ours_text = edited(&base, SHALL, "shall: \"publish a link.\"");
    let theirs_text = edited(&base, SHALL, "shall: \"publish a private link.\"");
    let output = driver(&scratch, [&base, &ours_text, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!("{}: 1 merge conflict written\n", spec_path())
    );
    let merged = ours(&scratch);
    assert!(
        merged.contains("      - field: statement.shall\n"),
        "{merged}"
    );
    assert!(!stderr(&output).contains(".merge_file"));
}

#[test]
fn an_unreadable_input_is_named_with_where_and_ours_is_unchanged() {
    let (scratch, base) = setup();
    scratch.edit(FEATURE, "\nslug:", " # a note\nslug:");
    let theirs_text = fs::read_to_string(scratch.file(FEATURE)).unwrap();
    let output = driver(&scratch, [&base, &base, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(
        message.starts_with(&format!("{}:1:", spec_path())) && message.contains(": theirs: "),
        "{message}"
    );
    assert!(!message.contains(".merge_file"), "{message}");
    assert_eq!(ours(&scratch), base);
}

#[test]
fn an_input_that_carries_a_key_twice_exits_1_naming_it_and_both_sites_and_ours_is_unchanged() {
    let (scratch, base) = setup();
    let key = "00000000-0000-4000-8000-000000000034";
    let start = base.find(&format!("      - key: {key}\n")).unwrap();
    let criterion: String = base[start..]
        .split_inclusive('\n')
        .enumerate()
        .take_while(|(index, line)| *index == 0 || line.starts_with("        "))
        .map(|(_, line)| line)
        .collect();
    let criterion = criterion.as_str();
    let theirs_text = edited(&base, criterion, &format!("{criterion}{criterion}"));
    let output = driver(&scratch, [&base, &base, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(1));
    let [first, second] = &key_sites(&theirs_text, key)[..] else {
        panic!("{theirs_text}")
    };
    assert_eq!(
        stderr(&output),
        format!(
            "{}:{first}, {second}: theirs: the key {key} is carried twice\n",
            spec_path()
        )
    );
    assert_eq!(ours(&scratch), base);
}

/// The `<line>:<column>` of each `key` field of `text` that carries `key`, at its value.
fn key_sites(text: &str, key: &str) -> Vec<String> {
    let field = format!("key: {key}");
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let column = line.find(&field)? + "key: ".len() + 1;
            Some(format!("{}:{column}", index + 1))
        })
        .collect()
}

#[test]
fn a_path_below_the_top_level_is_merged_from_its_spec_directory_and_named_as_given() {
    let (scratch, base) = setup();
    let ours_text = edited(&base, SHALL, "shall: \"publish a link.\"");
    let theirs_text = edited(&base, SHALL, "shall: \"publish a private link.\"");
    let path = format!("sub/{}", spec_path());
    let output = driver(&scratch, [&base, &ours_text, &theirs_text], &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!("{path}: 1 merge conflict written\n")
    );
}

#[test]
fn a_path_with_no_spec_directory_exits_1_naming_it() {
    let (scratch, base) = setup();
    let output = driver(&scratch, [&base, &base, &base], "docs/notes.yaml");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "docs/notes.yaml: not under a `spec` directory\n"
    );
    assert_eq!(ours(&scratch), base);
}

/// A lint configuration that disables `rule`.
fn disabling(rule: &str) -> String {
    format!("rules:\n  - rule: {rule}\n    enabled: false\n")
}

/// The file of a copy of another document's Interface.
const COPY: &str = "spec/documents/format/document-lookup.yaml";

/// Such a copy, pinned at the publish sequence `sequence`.
fn pinned(sequence: u32) -> String {
    format!("publishSequence: {sequence}\n")
}

#[test]
fn the_lint_configuration_changed_or_added_apart_exits_1_naming_the_path_and_ours_is_unchanged() {
    let [base, ours_text, theirs_text] = ["SH-002", "SH-003", "LQ-007"].map(disabling);
    // git gives an empty base where both sides added the file.
    for base in [&base, ""] {
        let scratch = Scratch::with_reading_list();
        let versions = [base, &ours_text, &theirs_text];
        let output = driver(&scratch, versions, "spec/lint.yaml");
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            stderr(&output),
            "spec/lint.yaml: both sides changed the lint configuration to different contents\n"
        );
        assert_eq!(ours(&scratch), ours_text);
    }
}

#[test]
fn a_lint_configuration_or_a_copy_both_sides_added_one_of_them_empty_is_the_other_one_and_exits_0()
{
    for (path, text) in [("spec/lint.yaml", disabling("SH-002")), (COPY, pinned(4))] {
        for versions in [["", "", text.as_str()], ["", &text, ""]] {
            let scratch = Scratch::with_reading_list();
            let output = driver(&scratch, versions, path);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(ours(&scratch), text, "{path}: {versions:?}");
        }
    }
}

#[test]
fn the_monitoring_declaration_changed_or_added_apart_exits_1_and_ours_is_unchanged() {
    let declaring = |kind: &str| format!("sources:\n  - name: shelf\nevents:\n  - name: {kind}\n");
    let [base, ours_text, theirs_text] = ["search", "checkout", "page_view"].map(declaring);
    // git gives an empty base where both sides added the file.
    for base in [&base, ""] {
        let scratch = Scratch::with_reading_list();
        let versions = [base, &ours_text, &theirs_text];
        let output = driver(&scratch, versions, "spec/berth.yaml");
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            stderr(&output),
            "spec/berth.yaml: both sides changed the monitoring declaration to different contents\n"
        );
        assert_eq!(ours(&scratch), ours_text);
    }
}

#[test]
fn a_copy_changed_or_added_apart_exits_1_naming_the_path_and_the_copy_and_ours_is_unchanged() {
    let [base, ours_text, theirs_text] = [3, 4, 5].map(pinned);
    // git gives an empty base where both sides added the file.
    for base in [&base, ""] {
        let scratch = Scratch::with_reading_list();
        let output = driver(&scratch, [base, &ours_text, &theirs_text], COPY);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            stderr(&output),
            format!(
                "{COPY}: both sides changed the copy of another document's Interface to different \
                 contents\n"
            )
        );
        assert_eq!(ours(&scratch), ours_text);
    }
}

#[test]
fn an_empty_base_is_an_absent_one_and_a_field_the_sides_disagree_on_keeps_ours() {
    let (scratch, base) = setup();
    let theirs_text = edited(
        &base,
        "while: \"a list is shared\"",
        "while: \"a list is public\"",
    );
    let output = driver(&scratch, ["", &base, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let merged = ours(&scratch);
    assert!(merged.contains("while: \"a list is shared\""), "{merged}");
    assert!(
        merged.contains("      - field: statement.while\n        ours: \"a list is shared\"\n        theirs: \"a list is public\"\n"),
        "{merged}"
    );
}

#[test]
fn a_label_two_publishes_gave_apart_is_named_with_the_command_that_settles_it() {
    let scratch = Scratch::with_reading_list();
    let base = fs::read_to_string(scratch.file("labels.yaml")).unwrap();
    let binding =
        |n: u32| format!("  - key: 01a13099-7453-76e1-9b96-9210000000a{n}\n    label: RQ-90\n");
    let ours_text = format!("{base}{}", binding(1));
    let theirs_text = format!("{base}{}", binding(2));
    let output = driver(
        &scratch,
        [&base, &ours_text, &theirs_text],
        "spec/labels.yaml",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "spec/labels.yaml: 1 merge conflict written\n\
         spec/labels.yaml: label RQ-90 was given apart by two publishes; run `loft publish` on \
         the publish branch to settle it\n"
    );
    assert!(ours(&scratch).contains("  - field: bindings\n"));
}

#[test]
fn the_json_document_of_a_merge_names_the_path_and_the_conflicts_written() {
    let (scratch, base) = setup();
    let ours_text = edited(&base, SHALL, "shall: \"publish a link.\"");
    let theirs_text = edited(&base, SHALL, "shall: \"publish a private link.\"");
    let conflicted = driver_with(
        &scratch,
        [&base, &ours_text, &theirs_text],
        &spec_path(),
        &JSON,
    );
    assert_eq!(conflicted.status.code(), Some(1));
    let document = json_of(&conflicted);
    assert_eq!(document["outcome"], "conflicted");
    assert_eq!(document["path"], spec_path());
    assert_eq!(
        (document["conflicts"].clone(), document["disputed"].clone()),
        (json!(1), json!([]))
    );
    let clean = driver_with(&scratch, [&base, &ours_text, &base], &spec_path(), &JSON);
    assert_eq!(clean.status.code(), Some(0), "{}", stderr(&clean));
    let document = json_of(&clean);
    assert_eq!(
        (document["outcome"].clone(), document["conflicts"].clone()),
        (json!("merged"), json!(0))
    );
}

#[test]
fn the_json_document_of_a_merge_names_each_disputed_label() {
    let scratch = Scratch::with_reading_list();
    let base = fs::read_to_string(scratch.file("labels.yaml")).unwrap();
    let binding =
        |n: u32| format!("  - key: 01a13099-7453-76e1-9b96-9210000000a{n}\n    label: RQ-90\n");
    let ours_text = format!("{base}{}", binding(1));
    let theirs_text = format!("{base}{}", binding(2));
    let output = driver_with(
        &scratch,
        [&base, &ours_text, &theirs_text],
        "spec/labels.yaml",
        &JSON,
    );
    assert_eq!(json_of(&output)["disputed"], json!(["RQ-90"]));
}

#[test]
fn a_refused_merge_is_listed_among_the_json_document_s_errors() {
    let (scratch, base) = setup();
    let output = driver_with(
        &scratch,
        [&base, &base, &base],
        "elsewhere/file.yaml",
        &JSON,
    );
    assert_eq!(output.status.code(), Some(1));
    let document = json_of(&output);
    assert_eq!(document["outcome"], "error");
    let error = &document["errors"][0];
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("elsewhere/file.yaml"),
        "{error}"
    );
}

#[test]
fn a_record_both_sides_move_apart_exits_1_with_a_parent_conflict_that_verify_names() {
    let scratch = Scratch::with_reading_list();
    let git = GitScenario::clean_on("main");
    let published = scratch.loft_with(&["publish"], Some(&git), &Clock::fixed(EPOCH));
    assert_eq!(published.status.code(), Some(0), "{}", stderr(&published));
    let base = fs::read_to_string(scratch.file(FEATURE)).unwrap();
    let criteria = "    criteria:\n";
    let start = base
        .find("    criteria:\n      - key: 00000000-0000-4000-8000-000000000034")
        .unwrap();
    let end = base
        .find("  - key: 00000000-0000-4000-8000-000000000035")
        .unwrap();
    let item = &base[start + criteria.len()..end];
    let without = base.replacen(&base[start..end], "", 1);
    let ours_text = without.replacen(criteria, &format!("{criteria}{item}"), 1);
    let theirs_text = format!(
        "{without}  - key: 00000000-0000-4000-8000-000000000099\n    statement:\n      \
         text: \"A list is shared.\"\n{criteria}{item}"
    );
    let output = driver(&scratch, [&base, &ours_text, &theirs_text], &spec_path());
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        format!("{}: 1 merge conflict written\n", spec_path())
    );
    let merged = ours(&scratch);
    assert!(merged.contains("          - field: parent\n"), "{merged}");
    assert_eq!(merged.matches("000000000034\n").count(), 1, "{merged}");
    fs::write(scratch.file(FEATURE), &merged).unwrap();
    let verified = scratch.loft(&["verify"]);
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        stderr(&verified).contains("unresolved merge conflict ")
            && stderr(&verified).contains(" over `parent`"),
        "{}",
        stderr(&verified)
    );
}
