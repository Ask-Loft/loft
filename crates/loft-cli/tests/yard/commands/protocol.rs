//! `loft yard protocol` as a process: the protocol's version, `loft`'s own, and the formats it
//! reads and writes, the same inside and outside a repository, with nothing written; and the
//! record of each protocol version's fields, which a field removed or renamed from a yard
//! command's schema breaks until the protocol's version is raised; and, for a session the host
//! names, whether the working tree of its main agent uses Loft.

use std::fs;

use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use super::schema_fields;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};
use crate::common::{EPOCH, Scratch, workspace};
use crate::yard::agents::on_request::on_request;

fn protocol(scratch: &Scratch, git: Option<&GitScenario>) -> Value {
    protocol_with(scratch, git, &[])
}

/// The report of a run with `variables` set in its environment.
fn protocol_with(
    scratch: &Scratch,
    git: Option<&GitScenario>,
    variables: &[(&str, &str)],
) -> Value {
    let output = scratch
        .command(git, &Clock::fixed(EPOCH))
        .envs(variables.iter().copied())
        .args(["yard", "protocol", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    document("protocol", &output)
}

#[test]
fn the_report_gives_the_protocol_s_version_as_one_integer() {
    let report = protocol(&Scratch::empty(), None);
    assert!(
        report["protocol"]
            .as_u64()
            .is_some_and(|version| version >= 1)
    );
}

#[test]
fn the_report_gives_loft_s_own_version() {
    let report = protocol(&Scratch::empty(), None);
    assert_eq!(report["loft"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn the_report_lists_every_format_it_reads_and_names_the_one_it_writes() {
    let report = protocol(&Scratch::empty(), None);
    assert_eq!(report["formats"]["writes"], "yardlog/5");
    assert_eq!(
        report["formats"]["reads"],
        serde_json::json!([
            "yardlog/1",
            "yardlog/2",
            "yardlog/3",
            "yardlog/4",
            "yardlog/5"
        ])
    );
}

#[test]
fn the_report_is_the_same_inside_and_outside_a_git_repository_and_writes_no_file() {
    let scratch = Scratch::empty();
    let before = snapshot(&scratch.0);
    let outside = protocol(&scratch, Some(&GitScenario::outside_repository()));
    let inside = protocol(&scratch, Some(&GitScenario::clean_on("main")));
    let without_git = protocol(&scratch, None);
    assert_eq!(outside, inside);
    assert_eq!(inside, without_git);
    assert!(snapshot(&scratch.0) == before, "a file changed");
    assert!(!scratch.home().join(".yard").exists());
}

#[test]
fn the_report_names_the_home_directory_and_the_one_loft_yard_home_moves_it_to() {
    let scratch = Scratch::empty();
    let report = protocol(&scratch, None);
    let default = scratch.home().join(".yard");
    assert_eq!(report["home"], default.to_str().unwrap());
    let moved = scratch.home().join("elsewhere/yard-dev");
    let report = protocol_with(
        &scratch,
        None,
        &[("LOFT_YARD_HOME", moved.to_str().unwrap())],
    );
    assert_eq!(report["home"], moved.to_str().unwrap());
    assert!(!moved.exists(), "the report wrote its home");
}

#[test]
fn the_report_gives_no_home_where_no_home_directory_is_known() {
    let scratch = Scratch::empty();
    let report = protocol_with(
        &scratch,
        None,
        &[("HOME", "relative"), ("USERPROFILE", "relative")],
    );
    assert!(report.get("home").is_none(), "{report}");
    assert!(report["protocol"].as_u64().is_some());
}

/// The fields each version of the protocol promised, under `testdata/yard/protocol/`.
fn promised(version: u64) -> Vec<String> {
    let path = workspace().join(format!("testdata/yard/protocol/{version}.txt"));
    fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("no record of protocol {version}: {}", path.display()))
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The fields the protocol's version promised that the schemas no longer hold.
fn broken(promised: &[String], fields: &[String]) -> Vec<String> {
    promised
        .iter()
        .filter(|field| !fields.contains(field))
        .cloned()
        .collect()
}

fn current() -> Vec<String> {
    let version = protocol(&Scratch::empty(), None)["protocol"]
        .as_u64()
        .unwrap();
    promised(version)
}

#[test]
fn a_field_removed_or_renamed_from_a_yard_schema_needs_a_new_protocol_version() {
    let promised = current();
    let fields = schema_fields();
    assert_eq!(broken(&promised, &fields), Vec::<String>::new());
    let renamed: Vec<String> = fields
        .iter()
        .map(|field| field.replace("/properties/revision", "/properties/rev"))
        .collect();
    assert_ne!(broken(&promised, &renamed), Vec::<String>::new());
}

#[test]
fn a_field_added_to_a_yard_schema_leaves_the_protocol_s_version_as_it_was() {
    let promised = current();
    let mut fields = schema_fields();
    fields.push("yard-read/oneOf/0/properties/somethingNew".to_owned());
    assert_eq!(broken(&promised, &fields), Vec::<String>::new());
}

#[test]
fn host_aware_callers_and_adapter_descriptors_use_protocol_two_or_later() {
    let version = protocol(&Scratch::empty(), None)["protocol"]
        .as_u64()
        .unwrap();
    assert!(version >= 2, "{version}");
}

#[test]
fn protocol_4_and_every_later_one_let_serve_take_listen_and_join() {
    let version = protocol(&Scratch::empty(), None)["protocol"]
        .as_u64()
        .unwrap();
    assert!(version >= 4, "{version}");
    let help = Scratch::empty().loft(&["yard", "serve", "--help"]);
    let said = String::from_utf8_lossy(&help.stdout);
    assert!(
        said.contains("--listen") && said.contains("--join"),
        "{said}"
    );
}

#[test]
fn protocol_5_and_every_later_one_let_serve_take_background() {
    let version = protocol(&Scratch::empty(), None)["protocol"]
        .as_u64()
        .unwrap();
    assert!(version >= 5, "{version}");
    let help = Scratch::empty().loft(&["yard", "serve", "--help"]);
    let said = String::from_utf8_lossy(&help.stdout);
    assert!(said.contains("--background"), "{said}");
}

#[test]
fn protocol_6_and_every_later_one_let_assembly_start_start_an_assembly() {
    let version = protocol(&Scratch::empty(), None)["protocol"]
        .as_u64()
        .unwrap();
    assert!(version >= 6, "{version}");
    let help = Scratch::empty().loft(&["yard", "assembly", "--help"]);
    let said = String::from_utf8_lossy(&help.stdout);
    for command in ["start", "back"] {
        assert!(said.contains(&format!("  {command} ")), "{said}");
    }
}

#[test]
fn the_report_gives_protocol_7_under_which_flush_and_status_exist() {
    assert_eq!(protocol(&Scratch::empty(), None)["protocol"], 7);
    let help = Scratch::empty().loft(&["yard", "--help"]);
    let said = String::from_utf8_lossy(&help.stdout);
    for command in ["flush", "status"] {
        assert!(said.contains(&format!("  {command} ")), "{said}");
    }
}

#[test]
fn the_report_names_the_claude_observation_format_one_beside_protocol_seven() {
    let report = protocol(&Scratch::empty(), None);
    assert_eq!(report["protocol"], 7);
    assert_eq!(report["claudeObservations"], 1);
}

/// The commands `loft yard assembly --help` lists, but `help`.
fn assembly_commands() -> Vec<String> {
    let help = Scratch::empty().loft(&["yard", "assembly", "--help"]);
    let said = String::from_utf8_lossy(&help.stdout).into_owned();
    (said.lines())
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|command| *command != "help")
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_report_lists_each_action_that_loft_yard_assembly_of_this_loft_runs() {
    let report = protocol(&Scratch::empty(), None);
    let listed: Vec<String> = (report["assemblyActions"].as_array())
        .expect("assemblyActions")
        .iter()
        .map(|action| action.as_str().unwrap().to_owned())
        .collect();
    for action in ["start", "pause", "resume", "back", "pr", "size", "ship"] {
        assert!(listed.iter().any(|each| each == action), "{listed:?}");
    }
    assert_eq!(listed, assembly_commands());
    for action in &listed {
        let help = Scratch::empty().loft(&["yard", "assembly", action, "--help"]);
        assert_eq!(help.status.code(), Some(0), "{action}");
    }
    let unknown = Scratch::empty().loft(&["yard", "assembly", "launch", "--help"]);
    assert_eq!(unknown.status.code(), Some(2));
}

#[test]
fn the_actions_join_the_report_beside_every_field_it_gave_before() {
    let report = protocol(&Scratch::empty(), None);
    assert!(report.get("assemblyActions").is_some(), "{report}");
    assert_eq!(report["protocol"], 7, "the protocol's version is unchanged");
    for field in ["loft", "formats", "workingTree", "claudeObservations"] {
        assert!(report.get(field).is_some(), "{field}: {report}");
    }
    let promised = current();
    assert_eq!(broken(&promised, &schema_fields()), Vec::<String>::new());
}

#[test]
fn one_report_holds_both_the_observation_format_and_that_yard_client_waits() {
    let yard = on_request(Yard::with_spec());
    let report = document("protocol", &yard.run(&["protocol"]));
    assert_eq!(report["schema"], "loft-yard-protocol/6");
    assert_eq!(report["protocol"], 7);
    assert_eq!(report["claudeObservations"], 1);
    assert_eq!(report["claudeToolDenials"], true);
    assert_eq!(report["workingTree"]["onRequest"], true);
}

/// A Yard whose session `s1` keeps its working stage in another worktree, which it returns.
fn working_elsewhere() -> (Yard, Scratch) {
    let yard = Yard::new();
    let there = Scratch::empty();
    yard.write(
        "s1",
        r#"[{"id":"there","kind":"stage","title":"There","status":"active"}]"#,
        &["--tree", &there.0.display().to_string()],
    );
    (yard, there)
}

/// What `loft yard protocol` run in the Yard's tree with `args` reports of the working tree.
fn working_tree(yard: &Yard, args: &[&str]) -> Value {
    let mut all = vec!["protocol"];
    all.extend_from_slice(args);
    document("protocol", &yard.run(&all))["workingTree"].clone()
}

#[test]
fn a_session_whose_working_stage_lies_in_another_worktree_that_uses_loft_is_reported_as_using_it() {
    let (yard, _there) = working_elsewhere();
    assert_eq!(
        working_tree(&yard, &["--session", "s1"]),
        json!({"usesLoft": true, "by": "yard-log"})
    );
    assert_eq!(working_tree(&yard, &[]), json!({"usesLoft": false}));
}

#[test]
fn a_session_with_no_working_stage_in_another_worktree_gets_the_report_of_the_directory() {
    let (yard, _there) = working_elsewhere();
    assert_eq!(
        working_tree(&yard, &["--session", "s2"]),
        working_tree(&yard, &[])
    );
    yard.write("s3", crate::common::yard::ASK, &[]);
    assert_eq!(
        working_tree(&yard, &["--session", "s2"]),
        json!({"usesLoft": true, "by": "yard-log"})
    );
}

#[test]
fn host_names_the_session_s_host_and_claude_code_is_taken_where_it_names_none() {
    let (yard, _there) = working_elsewhere();
    let claude = json!({"usesLoft": true, "by": "yard-log"});
    assert_eq!(
        working_tree(&yard, &["--host", "claude-code", "--session", "s1"]),
        claude
    );
    assert_eq!(working_tree(&yard, &["--session", "s1"]), claude);
    assert_eq!(
        working_tree(&yard, &["--host", "codex", "--session", "s1"]),
        json!({"usesLoft": false})
    );
}
