//! `loft yard assembly start`: the branch's Yard Log opened as an Assembly's, on the line
//! `greenfield`, at Intent; and the starts it refuses, which change no file.

use serde_json::Value;

use super::{ASK_AT_ORDER, start, started};
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, EPOCH_TEXT, Yard, block};

fn stations(read: &Value) -> Vec<(String, String, String)> {
    read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stage| {
            let body = &stage["version"]["body"];
            (
                stage["id"].as_str().unwrap().to_owned(),
                body["station"].as_str().unwrap().to_owned(),
                body["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_start_opens_the_branch_s_yard_log_with_a_stage_for_each_station_and_order_active() {
    let yard = Yard::new();
    let (output, started) = start(&yard, &["--name", "A shelf for books"]);
    assert!(output.status.success(), "{started}");
    let read = yard.read("s1", &[]);
    let expected: Vec<(String, String, String)> = [
        ("order", "active"),
        ("specify", "planned"),
        ("build", "planned"),
        ("qa", "planned"),
        ("ship", "planned"),
    ]
    .into_iter()
    .map(|(id, status)| (id.to_owned(), id.to_owned(), status.to_owned()))
    .collect();
    assert_eq!(stations(&read), expected);
    let titles: Vec<&str> = read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stage| stage["version"]["body"]["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Intent", "Specify", "Build", "QA", "Ship"]);
    let order = block(&read, "order");
    assert_eq!(order["owner"]["session"], "s1");
    assert_eq!(read["yardLog"]["title"], BRANCH);
    assert_eq!(read["yardLog"]["opened"]["at"], EPOCH_TEXT);
}

#[test]
fn a_line_started_with_the_former_title_of_its_first_station_reads_with_the_present_one() {
    let yard = started();
    let kept = || -> Vec<(String, String)> {
        (snapshot(&yard.scratch.0).into_iter())
            .filter(|(path, _)| path.starts_with(".yard/"))
            .filter_map(|(path, bytes)| Some((path, String::from_utf8(bytes).ok()?)))
            .collect()
    };
    let formerly = |files: &[(String, String)]| -> usize {
        (files.iter())
            .map(|(_, text)| text.matches("title: \"Order\"").count())
            .sum()
    };
    for (path, text) in kept() {
        let text = text.replace("title: \"Intent\"", "title: \"Order\"");
        std::fs::write(yard.scratch.0.join(path), text).unwrap();
    }
    assert_eq!(formerly(&kept()), 2, "the line's title and the stage's");

    let read = yard.read("s1", &[]);
    let line = &read["yardLog"]["assembly"]["line"];
    assert_eq!(line["stations"][0]["title"], "Intent");
    assert_eq!(block(&read, "order")["version"]["body"]["title"], "Intent");

    yard.write("s1", ASK_AT_ORDER, &[]);
    assert_eq!(formerly(&kept()), 2, "a write keeps both titles");
}

#[test]
fn an_assembly_reads_with_its_key_its_name_its_line_and_its_first_cycle_at_order() {
    let yard = Yard::new();
    let (_, started) = start(&yard, &["--name", "A shelf for books"]);
    let read = yard.read("s1", &[]);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["key"], read["yardLog"]["key"]);
    assert_eq!(assembly["key"], started["assembly"]["key"]);
    assert_eq!(assembly["name"], "A shelf for books");
    assert_eq!(assembly["line"]["name"], "greenfield");
    let stations: Vec<&str> = assembly["line"]["stations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|station| station["id"].as_str().unwrap())
        .collect();
    assert_eq!(stations, ["order", "specify", "build", "qa", "ship"]);
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["state"], "at work");
    let cycles = assembly["cycles"].as_array().unwrap();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0]["station"], "order");
    assert_eq!(cycles[0]["started"]["revision"], 1);
    assert_eq!(cycles[0]["started"]["by"]["session"], "s1");
}

#[test]
fn an_assembly_started_with_no_name_is_named_after_its_branch() {
    let yard = Yard::new();
    let (_, started) = start(&yard, &[]);
    assert_eq!(started["assembly"]["name"], BRANCH);
}

#[test]
fn the_result_gives_the_key_and_its_short_form_the_name_the_base_the_revision_and_each_stage() {
    let yard = Yard::new();
    let (_, started) = start(&yard, &["--name", "Shelf"]);
    assert_eq!(started["outcome"], "started");
    let key = started["assembly"]["key"].as_str().unwrap();
    assert_eq!(started["assembly"]["short"], key[key.len() - 6..]);
    assert_eq!(started["branch"], BRANCH);
    assert_eq!(started["base"], "develop");
    assert_eq!(started["revision"], 1);
    let read = yard.read("s1", &[]);
    for stage in started["stages"].as_array().unwrap() {
        let id = stage["id"].as_str().unwrap();
        assert_eq!(stage["key"], block(&read, id)["key"], "{id}");
    }
    assert!(started["page"].get("available").is_some());
}

#[test]
fn the_start_records_its_base_branch_by_the_rule_a_write_that_opens_yard_log_follows() {
    let mut yard = Yard::new();
    yard.git = yard.git.clone().cut_from("main");
    assert_eq!(start(&yard, &[]).1["base"], "main");
    let mut named = Yard::new();
    named.git = named.git.clone().with_branch("trunk");
    assert_eq!(start(&named, &["--base", "trunk"]).1["base"], "trunk");
    let mut defaulted = Yard::new();
    defaulted.git = defaulted.git.clone().with_branch("release");
    let (_, started) = start(&defaulted, &["--default-base", "release"]);
    assert_eq!(started["base"], "release");
    assert_eq!(defaulted.read("s1", &[])["yardLog"]["base"], "release");
}

#[test]
fn a_start_on_a_branch_that_has_a_yard_log_is_refused_naming_the_branch_and_changes_no_file() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = start(&yard, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["outcome"], "refused");
    assert_eq!(refused["errors"][0]["kind"], "exists");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains(&format!("`{BRANCH}`")), "{message}");
    assert!(message.contains("cut a branch"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_second_start_on_an_assembly_s_branch_is_refused_and_changes_no_file() {
    let yard = Yard::new();
    start(&yard, &[]);
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = start(&yard, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "exists");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_start_whose_base_branch_is_the_branch_itself_is_refused_and_changes_no_file() {
    let yard = Yard::new();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = start(&yard, &["--base", BRANCH]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "base");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("a branch of its own"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_start_whose_base_names_no_branch_of_the_repository_is_refused_and_changes_no_file() {
    let mut elsewhere = Yard::new();
    elsewhere.git = elsewhere.git.clone().with_remote_branch("up/trunk");
    let starts: [(&Yard, &[&str]); 3] = [
        (&Yard::new(), &["--default-base", "trunk"]),
        (&Yard::new(), &["--base", "trunk"]),
        (&elsewhere, &["--base", "trunk"]),
    ];
    for (yard, extra) in starts {
        let before = snapshot(&yard.scratch.0);
        let (output, refused) = start(yard, extra);
        assert_eq!(output.status.code(), Some(1), "{extra:?}");
        assert_eq!(refused["outcome"], "refused", "{extra:?}");
        assert_eq!(refused["errors"][0]["kind"], "base", "{extra:?}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains("`trunk`"), "{message}");
        assert!(
            message.contains("the branch this one was cut from"),
            "{message}"
        );
        assert!(message.contains("`--base`"), "{message}");
        assert!(
            snapshot(&yard.scratch.0) == before,
            "{extra:?}: a file changed"
        );
    }
}

#[test]
fn the_refusal_of_a_missing_base_says_whether_base_or_the_default_named_it() {
    let refusal = |extra: &[&str]| {
        let (_, refused) = start(&Yard::new(), extra);
        refused["errors"][0]["message"].as_str().unwrap().to_owned()
    };
    let named = refusal(&["--base", "trunk"]);
    assert!(named.contains("`--base` names `trunk`"), "{named}");
    assert!(!named.contains("default"), "{named}");
    let defaulted = refusal(&["--default-base", "trunk"]);
    assert!(defaulted.contains("default base `trunk`"), "{defaulted}");
    assert!(
        defaulted.contains("git names no local branch this one was cut from"),
        "{defaulted}"
    );
}

#[test]
fn a_start_takes_a_remote_tracking_branch_or_the_one_remote_s_branch_of_that_name_as_base() {
    let remote = |remotes: &[&str]| {
        let mut yard = Yard::new();
        for name in remotes {
            yard.git = (yard.git.clone())
                .with_remote_branch(&format!("{name}/trunk"))
                .with_config(
                    &format!("remote.{name}.url"),
                    "https://example.com/shelf.git",
                );
        }
        yard
    };
    let taken = |yard: &Yard, base: &str| {
        let (output, started) = start(yard, &["--base", base]);
        assert!(output.status.success(), "{started}");
        assert_eq!(started["base"], base);
    };
    taken(&remote(&["origin"]), "origin/trunk");
    taken(&remote(&["origin"]), "trunk");
    taken(&remote(&["origin", "up"]), "up/trunk");
    let (output, refused) = start(&remote(&["origin", "up"]), &["--base", "trunk"]);
    assert_eq!(output.status.code(), Some(1), "two remotes have a trunk");
    assert_eq!(refused["errors"][0]["kind"], "base");
}

#[test]
fn a_start_takes_the_local_branch_git_s_reflog_of_the_branch_or_of_head_gives_as_base() {
    let mut cut = Yard::new();
    cut.git = cut.git.clone().cut_from("feat/yard");
    let mut checked_out = Yard::new();
    checked_out.git = checked_out.git.clone().checked_out_from("feat/yard");
    for yard in [cut, checked_out] {
        let (output, started) = start(&yard, &["--default-base", "trunk"]);
        assert!(output.status.success(), "{started}");
        assert_eq!(started["base"], "feat/yard");
    }
}

#[test]
fn a_start_on_a_detached_head_is_refused_saying_an_assembly_belongs_to_a_branch() {
    let mut yard = Yard::new();
    yard.git = yard.git.clone().detached();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = start(&yard, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["outcome"], "error");
    assert_eq!(refused["errors"][0]["kind"], "detached");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("an Assembly belongs to a branch"),
        "{message}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}
