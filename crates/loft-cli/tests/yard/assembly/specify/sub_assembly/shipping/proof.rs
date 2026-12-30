//! QA's proof of a main Assembly through the commands: its `trace` view covers each criterion of
//! the main's whole approved spec diff, its sub-assemblies' parts included, though the base now
//! holds a merged part and the branch changes it no longer, with the tests linked to each and
//! whether it passes; a criterion with no linked test reads as not verified.

use std::fs;

use serde_json::{Value, json};

use super::super::{ADD_A_BOOK, ADDED, SERVED, SHARE_A_LIST, at_once, main_planned};
use crate::common::base::COMMIT;
use crate::common::yard::Yard;
use crate::common::{Scratch, tree};
use crate::yard::assembly::prove;

/// The test linked to [`SERVED`].
const TEST: &str = "an_edit_through_the_link_is_refused";

/// Makes the base `develop` of the main in `yard` hold the Reading List with Keep a shelf's part
/// as the main's approved spec diff has it, as that sub-assembly's merge brought it in.
fn base_holds_keep_a_shelf(yard: &mut Yard) {
    let based = Scratch::with_reading_list();
    at_once(&based);
    let mut git = yard.git.clone().base("develop", COMMIT);
    for (number, (path, bytes)) in tree(&based.0).iter().enumerate() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let object = format!("{:040x}", 0x3000 + number);
        git = git.file_at("develop", &path.to_string(), &object, &text);
    }
    yard.git = git;
}

/// Links [`SERVED`] to [`TEST`] in the main's tree, and accepts the link.
fn linked(yard: &Yard) {
    let trace = format!(
        "format: loft-trace/2\nlinks:\n  - node: {SERVED}\n    tests:\n      - file: \
         \"tests/share.rs\"\n        name: \"{TEST}\"\n"
    );
    fs::write(yard.scratch.0.join("loft.trace.yaml"), trace).unwrap();
    fs::create_dir_all(yard.scratch.0.join("tests")).unwrap();
    let test = format!("#[test]\nfn {TEST}() {{\n    assert!(true);\n}}\n");
    fs::write(yard.scratch.0.join("tests/share.rs"), test).unwrap();
    let accepted = yard.loft(&["reconcile", "--accept", SERVED]);
    assert_eq!(accepted["accepted"], json!([SERVED]), "{accepted}");
}

/// The main of [`main_planned`] whose base holds Keep a shelf's part, Keep a shelf merged and
/// Share it dropped, its own task done, at QA with its check passed and its proof recorded: QA as
/// a read of the main gives it.
fn proved() -> Value {
    let mut yard = main_planned();
    base_holds_keep_a_shelf(&mut yard);
    let built = json!([
        {"id": "shelf", "kind": "task", "stage": "build", "title": "shelf", "state": "done"},
        {"id": "share", "kind": "task", "stage": "build", "title": "share", "state": "dropped",
         "reason": "Sharing waits."},
        {"id": "launch", "kind": "task", "stage": "build", "title": "launch", "state": "done"},
        {"id": "build", "kind": "stage", "title": "build", "status": "done"}
    ]);
    let written = yard.write("s1", &built.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    linked(&yard);
    prove(&yard);
    yard.read("s1", &[])["yardLog"]["assembly"]["qa"].clone()
}

/// The criterion `key` of QA's proof `qa`.
fn criterion<'a>(qa: &'a Value, key: &str) -> &'a Value {
    let criteria = qa["proof"]["criteria"].as_array().unwrap();
    (criteria.iter())
        .find(|criterion| criterion["key"] == key)
        .unwrap_or_else(|| panic!("no criterion {key} in {qa}"))
}

#[test]
fn a_criterion_of_a_sub_assembly_s_part_the_base_now_holds_is_covered_as_the_main_s_own() {
    let qa = proved();
    let added = criterion(&qa, ADDED);
    assert_eq!(added["feature"], ADD_A_BOOK, "{added}");
    assert!(
        added["name"].as_str().unwrap().contains("at once"),
        "{added}"
    );
}

#[test]
fn a_criterion_of_a_dropped_sub_assembly_s_part_is_covered_as_the_main_s_own_with_its_tests() {
    let qa = proved();
    let served = criterion(&qa, SERVED);
    assert_eq!(served["feature"], SHARE_A_LIST, "{served}");
    assert_eq!(served["tests"][0]["name"], TEST, "{served}");
    assert_eq!(served["passes"], true, "{served}");
}

#[test]
fn a_criterion_of_the_main_s_approved_spec_diff_with_no_linked_test_reads_as_not_verified() {
    let qa = proved();
    let added = criterion(&qa, ADDED);
    assert_eq!(added["tests"], json!([]), "{added}");
    assert_eq!(added["passes"], false, "{added}");
    assert_eq!(qa["proof"]["passes"], false, "{qa}");
}
