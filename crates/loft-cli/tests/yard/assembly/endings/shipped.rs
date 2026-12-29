//! What Yard Client keeps of an Assembly that ships, and the size later work takes by it: a merged
//! pull request keeps in the home the record of what the Assembly took, for the repository it
//! shipped in; `loft yard assembly size` sizes work by the shipped Assemblies the home records
//! and the tree's `.yard/` holds, each once, or by its reach, and writes no file; its help names
//! each of the reach's five figures.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::{Value, json};
use yardlog::YardLogKey;
use yardlog::assembly::sizing::shipped::Shipped;
use yardlog::record::intent::{Reach, Size};
use yardlog_store::home::Home;

use super::{approved_to_ship, merged_into_base, pr};
use crate::common::help::help;
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{EPOCH_TEXT, Yard, document};
use crate::yard::assembly::assembly;

/// The five figures of a reach, as the reach names them.
const FIGURES: [&str; 5] = ["features", "requirements", "criteria", "parts", "tasks"];

/// The arguments of `loft yard assembly size` for the reach `figures` gives, in the order of
/// [`FIGURES`].
fn arguments(figures: [&str; 5]) -> Vec<String> {
    (FIGURES.iter().zip(figures))
        .flat_map(|(name, figure)| [format!("--{name}"), figure.to_owned()])
        .collect()
}

/// Runs `loft yard assembly size` as session `s1`'s main agent for the reach `figures` gives, in
/// the order of [`FIGURES`].
fn sized(yard: &Yard, figures: [&str; 5]) -> (Output, Value) {
    let given = arguments(figures);
    let given: Vec<&str> = given.iter().map(String::as_str).collect();
    let output = yard.run(&[&["assembly", "size", "--session", "s1"][..], &given].concat());
    let document = document("assembly-size", &output);
    (output, document)
}

/// [`sized`], which succeeds.
fn size_of(yard: &Yard, figures: [&str; 5]) -> Value {
    let (output, sized) = sized(yard, figures);
    assert!(output.status.success(), "{sized}");
    assert_eq!(sized["outcome"], "sized", "{sized}");
    sized
}

/// The home of the runs in `yard`.
fn home(yard: &Yard) -> Home {
    Home::at(yard.scratch.home().join(".yard"))
}

/// The repository's git common directory, as `loft yard assembly size` names it.
fn common_dir(yard: &Yard) -> PathBuf {
    PathBuf::from(
        size_of(yard, ["0", "0", "0", "0", "0"])["commonDir"]
            .as_str()
            .unwrap(),
    )
}

/// What an Assembly named `name` of reach `figures`, in the order of [`FIGURES`], took: `days`
/// from its start to its merge.
fn took(name: &str, figures: [u32; 5], days: u64, main: bool) -> Shipped {
    let at = |seconds| yardlog::Time::from_unix_seconds(seconds).unwrap();
    let [features, requirements, criteria, parts, tasks] = figures;
    Shipped {
        key: YardLogKey::mint(),
        name: name.to_owned(),
        size: Some(Size::Medium),
        reach: Reach {
            features,
            requirements,
            criteria: Some(criteria),
            parts,
            tasks,
        },
        days,
        at_work: 3_600,
        cycles: 5,
        tokens: 1_000,
        counts: None,
        main,
        started_at: at(1_700_000_000),
        merged_at: at(1_700_000_000 + days * 86_400),
    }
}

/// The record the home keeps of the Assembly in `yard`, as JSON.
fn kept(yard: &Yard) -> Value {
    let read = yard.read("s1", &[]);
    let key = read["yardLog"]["key"].as_str().unwrap();
    let path = yard
        .scratch
        .home()
        .join(format!(".yard/shipped/{key}.json"));
    serde_json::from_slice(&fs::read(&path).unwrap_or_else(|_| panic!("no {}", path.display())))
        .unwrap()
}

/// The Assembly in `yard`, shipped through its merged pull request.
fn shipped(yard: &Yard) -> Value {
    let merged = [
        "--merge-commit",
        "m3m3m3m",
        "--merged-at",
        "2026-01-03T12:00:00Z",
    ];
    let (output, shipped) = pr(yard, "merged", &merged);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    shipped
}

/// The figures of the reach `record` gives, as the command takes them.
fn figures_of(record: &Value) -> [String; 5] {
    FIGURES.map(|name| record["reach"][name].to_string())
}

#[test]
fn a_figure_that_is_not_a_whole_number_of_0_or_more_is_refused_as_a_usage_error() {
    let yard = Yard::new();
    let before = snapshot(&yard.scratch.0);
    for figure in ["-1", "1.5", "two", ""] {
        let output = with_parts(&yard, figure);
        assert_eq!(output.status.code(), Some(2), "{figure}");
        let said = stderr(&output);
        assert!(said.contains("--parts"), "{figure}: {said}");
        assert!(output.stdout.is_empty(), "{figure}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

/// Runs `loft yard assembly size` with `parts` as the parts of the code.
fn with_parts(yard: &Yard, parts: &str) -> Output {
    let figures = arguments(["1", "1", "1", parts, "1"]);
    let figures: Vec<&str> = figures.iter().map(String::as_str).collect();
    yard.run(&[&["assembly", "size"][..], &figures].concat())
}

#[test]
fn a_figure_left_out_is_refused_as_a_usage_error() {
    let yard = Yard::new();
    let before = snapshot(&yard.scratch.0);
    for (left_out, name) in FIGURES.iter().enumerate() {
        let given = arguments(["1", "1", "1", "1", "1"]);
        let given: Vec<&str> = (given.chunks(2).enumerate())
            .filter(|(at, _)| *at != left_out)
            .flat_map(|(_, pair)| pair.iter().map(String::as_str))
            .collect();
        let output = yard.run(&[&["assembly", "size"][..], &given].concat());
        assert_eq!(output.status.code(), Some(2), "{name}");
        let said = stderr(&output);
        assert!(said.contains(&format!("--{name}")), "{name}: {said}");
        assert!(output.stdout.is_empty(), "{name}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn with_no_shipped_assembly_the_work_is_sized_from_its_reach_beside_the_bounds_of_each_size() {
    let yard = Yard::new();
    let sized = size_of(&yard, ["2", "5", "30", "1", "4"]);
    assert_eq!(sized["size"], "M");
    assert_eq!(sized["source"], "reach");
    assert_eq!(sized["reachSize"], "M");
    assert_eq!(
        sized["reach"],
        json!({"features": 2, "requirements": 5, "criteria": 30, "parts": 1, "tasks": 4})
    );
    assert_eq!(sized["compared"], json!([]));
    assert_eq!(
        sized["bounds"],
        json!([
            {"size": "S", "features": 1, "requirements": 4, "criteria": 18, "parts": 1,
             "tasks": 4, "days": 1},
            {"size": "M", "features": 3, "requirements": 12, "criteria": 54, "parts": 2,
             "tasks": 10, "days": 3},
            {"size": "L", "features": 6, "requirements": 30, "criteria": 135, "parts": 4,
             "tasks": 20, "days": 7},
        ])
    );
    assert_eq!(size_of(&yard, ["7", "0", "0", "0", "0"])["size"], "XL");
    // The criteria alone, past the bounds of S, of M and of L.
    for (criteria, size) in [("19", "M"), ("55", "L"), ("136", "XL")] {
        let sized = size_of(&yard, ["0", "0", criteria, "0", "0"]);
        assert_eq!(sized["size"], size, "{criteria}");
    }
}

#[test]
fn the_work_is_sized_by_the_shipped_assemblies_the_home_records_for_the_repository() {
    let yard = Yard::new();
    let repository = common_dir(&yard);
    let home = home(&yard);
    for (name, days) in [("Shelf", 4), ("Door", 6), ("Lamp", 9)] {
        home.keep_shipped(&repository, &took(name, [2, 6, 20, 2, 5], days, false))
            .unwrap();
    }
    // Of a like reach, and none of them counted: another repository's, and a main Assembly.
    let elsewhere = Path::new("/elsewhere/.git");
    home.keep_shipped(elsewhere, &took("Elsewhere", [2, 6, 20, 2, 5], 1, false))
        .unwrap();
    home.keep_shipped(&repository, &took("Main", [2, 6, 20, 2, 5], 1, true))
        .unwrap();
    // Of another reach, and so not compared.
    home.keep_shipped(&repository, &took("Hinge", [1, 1, 1, 1, 1], 1, false))
        .unwrap();
    let sized = size_of(&yard, ["3", "10", "40", "2", "8"]);
    assert_eq!(sized["size"], "L", "the median of 4, 6 and 9 days is 6");
    assert_eq!(sized["source"], "history");
    assert_eq!(sized["reachSize"], "M");
    let compared: Vec<_> = (sized["compared"].as_array().unwrap().iter())
        .map(|each| {
            (
                each["name"].clone(),
                each["days"].clone(),
                each["size"].clone(),
            )
        })
        .collect();
    assert_eq!(
        compared,
        [
            (json!("Shelf"), json!(4), json!("L")),
            (json!("Door"), json!(6), json!("L")),
            (json!("Lamp"), json!(9), json!("XL")),
        ]
    );
    assert_eq!(
        sized["compared"][0]["reach"],
        json!({"features": 2, "requirements": 6, "criteria": 20, "parts": 2, "tasks": 5})
    );
    assert!(sized["compared"][0]["key"].is_string());
    let fewer = size_of(&yard, ["1", "1", "1", "1", "1"]);
    assert_eq!(
        (&fewer["size"], &fewer["source"]),
        (&json!("S"), &json!("reach"))
    );
    assert_eq!(fewer["compared"][0]["name"], "Hinge");
}

#[test]
fn a_shipped_assembly_whose_record_holds_no_criteria_is_compared_as_one_whose_reach_holds_none() {
    let yard = Yard::new();
    let repository = common_dir(&yard);
    let home = home(&yard);
    // Kept by an earlier `loft`, whose records hold no criteria, and of S by their other figures.
    for (name, days) in [("Shelf", 1), ("Door", 1), ("Lamp", 5)] {
        let record = took(name, [1, 4, 0, 1, 4], days, false);
        home.keep_shipped(&repository, &record).unwrap();
        let path = home.shipped_dir().join(format!("{}.json", record.key));
        let mut kept: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        kept["reach"].as_object_mut().unwrap().remove("criteria");
        fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
    }
    let sized = size_of(&yard, ["1", "4", "18", "1", "4"]);
    assert_eq!(
        (&sized["size"], &sized["source"]),
        (&json!("S"), &json!("history")),
        "{sized}"
    );
    assert_eq!(sized["compared"].as_array().unwrap().len(), 3, "{sized}");
    assert_eq!(
        sized["compared"][0]["reach"],
        json!({"features": 1, "requirements": 4, "parts": 1, "tasks": 4})
    );
    // A work whose criteria pass the bounds of S is of another size than they are.
    let more = size_of(&yard, ["1", "4", "19", "1", "4"]);
    assert_eq!(more["compared"], json!([]), "{more}");
}

#[test]
fn a_merged_pull_request_keeps_in_the_home_the_record_of_what_the_assembly_took() {
    let yard = approved_to_ship();
    let read = yard.read("s1", &[]);
    // The tokens a session counted, and those of a totals format this `loft` does not read.
    let folder = yard.folder(read["branch"].as_str().unwrap()).join("tokens");
    fs::create_dir_all(&folder).unwrap();
    let counted = "tokens:\n  input: 100\n  cacheRead: 20\n  cacheWrite: 5\n  output: 30\n";
    fs::write(
        folder.join("s1.yaml"),
        format!("format: yardtokens/3\n{counted}"),
    )
    .unwrap();
    fs::write(
        folder.join("s2.yaml"),
        format!("format: yardtokens/99\n{counted}"),
    )
    .unwrap();
    shipped(&yard);
    let record = kept(&yard);
    assert_eq!(record["tokens"], 155, "as the page's head sums them");
    assert_eq!(record["key"], read["yardLog"]["key"]);
    assert_eq!(record["name"], read["yardLog"]["assembly"]["name"]);
    assert_eq!(record["repository"], read["commonDir"]);
    assert_eq!(record["mergedAt"], "2026-01-03T12:00:00Z");
    assert_eq!(record["startedAt"], EPOCH_TEXT);
    assert_eq!(record["days"], 3, "two and a half days, rounded up");
    assert_eq!(record["size"], "L", "the size the intent holds");
    assert_eq!(record["main"], false);
    assert_eq!(record["cycles"], 5, "Order, Specify, Build, QA and Ship");
    assert_eq!(record["atWork"], 0, "the clock stood still");
    // Its spec diff changes nothing the base holds, and no commit was made; the one task of
    // Build was done.
    assert_eq!(
        record["reach"],
        json!({"features": 0, "requirements": 0, "criteria": 0, "parts": 0, "tasks": 1})
    );
}

#[test]
fn an_assembly_read_as_shipped_with_no_recorded_merge_is_not_counted() {
    let mut yard = approved_to_ship();
    merged_into_base(&mut yard);
    assert_eq!(assembly(&yard)["state"], "shipped");
    let figures = ["0", "0", "0", "0", "1"];
    let sized = size_of(&yard, figures);
    assert_eq!(sized["compared"], json!([]), "{sized}");
    shipped(&yard);
    fs::remove_dir_all(home(&yard).shipped_dir()).unwrap();
    let sized = size_of(&yard, figures);
    assert_eq!(sized["compared"].as_array().unwrap().len(), 1, "{sized}");
}

#[test]
fn an_assembly_the_home_records_and_the_tree_holds_is_counted_once() {
    let yard = approved_to_ship();
    shipped(&yard);
    let record = kept(&yard);
    let figures = figures_of(&record);
    let figures = [0, 1, 2, 3, 4].map(|n| figures[n].as_str());
    let sized = size_of(&yard, figures);
    let compared = sized["compared"].as_array().unwrap();
    assert_eq!(compared.len(), 1, "{sized}");
    assert_eq!(compared[0]["key"], record["key"]);
    assert_eq!(compared[0]["days"], record["days"]);
    // With no record in the home, the tree's `.yard/` still holds it as shipped.
    fs::remove_dir_all(home(&yard).shipped_dir()).unwrap();
    let sized = size_of(&yard, figures);
    let compared = sized["compared"].as_array().unwrap();
    assert_eq!(compared.len(), 1, "{sized}");
    assert_eq!(compared[0]["key"], record["key"]);
}

#[test]
fn the_size_command_writes_no_file() {
    let yard = approved_to_ship();
    shipped(&yard);
    let tree = snapshot(&yard.scratch.0);
    let machine = snapshot(&yard.scratch.home());
    size_of(&yard, ["2", "6", "20", "2", "5"]);
    // A session no command has met yet, whose directory the home does not hold.
    let figures = arguments(["0", "0", "0", "0", "0"]);
    let figures: Vec<&str> = figures.iter().map(String::as_str).collect();
    let output = yard.run(&[&["assembly", "size", "--session", "s9"][..], &figures].concat());
    assert_eq!(document("assembly-size", &output)["outcome"], "sized");
    assert!(
        snapshot(&yard.scratch.0) == tree,
        "a file of the tree changed"
    );
    assert!(
        snapshot(&yard.scratch.home()) == machine,
        "a file of the home changed"
    );
}

#[test]
fn the_size_command_s_help_names_each_of_the_five_figures_the_work_is_sized_from() {
    let help = help(&["yard", "assembly", "size"]);
    let about = help.lines().next().unwrap_or_default();
    let figures =
        "from the Features, Requirements, criteria, parts of the code and tasks it reaches";
    assert!(about.contains(figures), "{about}");
}
