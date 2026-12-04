//! The shared cases, which the Claude mod's `consult.ts` is held to as well, and the patch
//! headers of a Codex edit.

use serde_json::Value;

use super::{Class, class_of, commands_of, loft_names, ordered, patched, programs, read_paths};

/// The classes of what a shell command's reading programs read, run from `dir`.
fn shell_reads(command: &str, dir: &str, trees: &[String]) -> Vec<Class> {
    let read = read_paths(&commands_of(command), dir);
    ordered(read.iter().map(|(path, from)| class_of(path, from, trees)))
}

fn loft_subcommands(command: &str) -> Vec<String> {
    loft_names(&commands_of(command))
}

/// The cases in `plugins/claude/loft/tests/events/consult-cases.ts`, which keeps them as JSON
/// between two markers so that both suites read one table.
fn cases() -> Value {
    let text = include_str!("../../../../../../plugins/claude/loft/tests/events/consult-cases.ts");
    let start = text.find("/* consult-cases:start */").unwrap() + "/* consult-cases:start */".len();
    let end = text.find("/* consult-cases:end */").unwrap();
    serde_json::from_str(&text[start..end]).unwrap()
}

fn trees(cases: &Value) -> Vec<String> {
    cases["trees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tree| tree.as_str().unwrap().to_owned())
        .collect()
}

fn names(classes: &[Class]) -> Vec<&'static str> {
    classes.iter().map(|class| class.name()).collect()
}

#[test]
fn each_path_of_the_shared_cases_takes_its_class() {
    let cases = cases();
    let trees = trees(&cases);
    for case in cases["paths"].as_array().unwrap() {
        let (path, dir) = (
            case["path"].as_str().unwrap(),
            case["dir"].as_str().unwrap(),
        );
        assert_eq!(
            class_of(path, dir, &trees).name(),
            case["class"],
            "{path} from {dir}"
        );
    }
}

#[test]
fn each_shell_command_of_the_shared_cases_reads_its_classes_and_names_its_loft_subcommands() {
    let cases = cases();
    let trees = trees(&cases);
    for case in cases["shell"].as_array().unwrap() {
        let (command, dir) = (
            case["command"].as_str().unwrap(),
            case["dir"].as_str().unwrap(),
        );
        let reads = names(&shell_reads(command, dir, &trees));
        assert_eq!(
            serde_json::json!(reads),
            case["reads"],
            "reads of {command:?}"
        );
        assert_eq!(
            serde_json::json!(loft_subcommands(command)),
            case["loft"],
            "loft of {command:?}"
        );
    }
}

#[test]
fn a_patch_edits_each_file_it_adds_updates_deletes_or_moves_to() {
    let patch = "*** Begin Patch\n\
                 *** Add File: spec/new.yaml\n\
                 +name: x\n\
                 *** Update File: src/a.rs\n\
                 *** Move to: src/b.rs\n\
                 @@\n\
                 -old\n\
                 +new\n\
                 *** Delete File: notes.md\n\
                 *** End Patch\n";
    assert_eq!(
        patched(patch),
        ["spec/new.yaml", "src/a.rs", "src/b.rs", "notes.md"]
    );
    assert_eq!(
        patched("*** Begin Patch\n*** End Patch\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_command_s_program_is_its_first_word_after_its_assignments_and_no_argument_is_kept() {
    let programs = |command: &str| programs(&commands_of(command));
    assert_eq!(
        programs("SECRET=hunter2 TZ=UTC cargo build --release && git status --short"),
        ["cargo", "git"]
    );
    assert_eq!(
        programs("(cd crates && ./run.sh one) | grep two; cargo fmt"),
        ["cd", "./run.sh", "grep", "cargo"]
    );
    assert_eq!(programs("TOKEN=hunter2"), Vec::<String>::new());
    assert_eq!(
        programs("cat <<EOF\nrm -rf /\nEOF\n\"my tool\" x"),
        ["cat", "my tool"]
    );
}
