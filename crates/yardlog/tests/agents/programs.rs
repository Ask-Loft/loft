//! The programs an Assembly's shell commands ran that ran no declared check, as a session's
//! consultation file counts them by stage and agent, and the file of the format before them,
//! which reads as it was written and is written in the current format.

use serde_json::json;
use yardlog::Time;
use yardlog::session::consult::{Consultation, Scope, Sums};
use yardlog::session::totals::Who;

fn at(second: u32) -> Time {
    format!("2026-01-01T10:00:{second:02}Z").parse().unwrap()
}

fn explore() -> Who {
    Who::Sub {
        id: "a1".to_owned(),
        kind: "Explore".to_owned(),
    }
}

fn programs(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// Each program `scope` counted, with its count.
fn counted(scope: &Scope) -> Vec<(&str, u64)> {
    (scope.programs.iter())
        .map(|(program, count)| (program.as_str(), *count))
        .collect()
}

#[test]
fn a_shell_command_counts_once_for_each_program_it_ran_by_stage_and_by_agent() {
    let mut consultation = Consultation::new("s1", "claude-code");
    let main = Who::Main;
    assert!(consultation.ran(&main, at(1), &programs(&["cargo", "git"]), Some("build")));
    assert!(consultation.ran(&main, at(2), &programs(&["cargo", "cargo"]), Some("build")));
    assert!(consultation.ran(&explore(), at(3), &programs(&["rg"]), Some("build")));
    assert!(!consultation.ran(&main, at(4), &[], Some("build")));
    let build = &consultation.stages["build"];
    assert_eq!(counted(&build.all), [("cargo", 2), ("git", 1), ("rg", 1)]);
    assert_eq!(counted(&build.agents[&main]), [("cargo", 2), ("git", 1)]);
    assert_eq!(counted(&build.agents[&explore()]), [("rg", 1)]);
    assert!(
        consultation.counted(),
        "a file of programs alone is written"
    );
    let text = consultation.text();
    assert!(
        text.contains("programs:\n      - program: \"cargo\"\n        count: 2\n"),
        "{text}"
    );
    let mut summed = Sums::default();
    summed.add(&consultation);
    assert_eq!(counted(&summed.stages["build"]), counted(&build.all));
    assert_eq!(counted(&summed.agents["Explore"]), [("rg", 1)]);
}

#[test]
fn a_consultation_file_of_the_format_before_reads_as_it_was_and_is_written_in_the_current_one() {
    let counts = json!({"specReads": 2, "codeReads": 1, "otherReads": 0, "loftReads": 1,
                        "specEdits": 0, "codeEdits": 3});
    let older = json!({
        "format": "yardconsult/1",
        "session": "s1",
        "host": "claude-code",
        "firstStarted": "2026-01-01T09:00:00Z",
        "lastStarted": "2026-01-01T09:30:00Z",
        "lastEnded": "2026-01-01T09:30:00Z",
        "counts": counts,
        "stages": [{
            "stage": "build",
            "counts": counts,
            "order": {"firstSpec": "2026-01-01T09:00:00Z", "codeEditsBeforeSpec": 0},
            "agents": [{"counts": counts, "order": {"codeEditsBeforeSpec": 0}}],
        }],
    });
    let mut consultation = Consultation::read(&older).expect("the format before reads");
    assert_eq!(consultation.counts.code_edits, 3);
    assert!(consultation.ran(&Who::Main, at(5), &programs(&["make"]), Some("build")));
    let text = consultation.text();
    assert!(
        text.starts_with("format: yardconsult/2\nsession: s1\nhost: claude-code\n"),
        "{text}"
    );
    assert!(
        text.contains("firstStarted: 2026-01-01T09:00:00Z\n")
            && text.contains("codeEdits: 3\n")
            && text.contains("firstSpec: 2026-01-01T09:00:00Z\n")
            && text.contains("program: \"make\"\n"),
        "{text}"
    );
}
