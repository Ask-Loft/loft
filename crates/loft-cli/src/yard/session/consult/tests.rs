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
fn a_path_from_a_windows_drive_or_share_is_absolute_and_moves_within_it() {
    let tree = r"C:\work\tree";
    for (path, dir, resolved) in [
        ("spec/a.yaml", tree, "C:/work/tree/spec/a.yaml"),
        (r"..\other\a.rs", tree, "C:/work/other/a.rs"),
        (r"D:\other\a.rs", tree, "D:/other/a.rs"),
        ("d:/other/./a.rs", "/work", "D:/other/a.rs"),
        (r"\\?\C:\work\tree\spec", "/", "C:/work/tree/spec"),
        (r"C:\..\..\a", tree, "C:/a"),
        (r"\\host\share\a\..\b", tree, "//host/share/b"),
        (r"\\?\UNC\host\share\b", tree, "//host/share/b"),
        ("..", r"\\host\share", "//host/share/"),
        // A backslash is a separator in no other path, nor one letter and a colon a drive alone.
        (r"a\b", "/work", r"/work/a\b"),
        ("c:a", "/work", "/work/c:a"),
    ] {
        assert_eq!(
            super::paths::resolve(path, dir).as_deref(),
            Some(resolved),
            "{path} from {dir}"
        );
    }
}

#[test]
fn what_runs_on_a_windows_drive_is_classed_and_committed_where_it_lies() {
    let trees = ["C:/work/tree".to_owned(), "D:/second".to_owned()];
    let tree = r"\\?\C:\work\tree";
    for (command, class) in [
        ("cat spec/a.yaml", Class::Spec),
        (r"cat src\a.rs", Class::Code),
        (r"cat D:\second\spec\a.yaml", Class::Spec),
        (r"cd D:\second && cat src/a.rs", Class::Code),
        (r"cat D:\elsewhere\a.rs", Class::Other),
    ] {
        assert_eq!(shell_reads(command, tree, &trees), [class], "{command}");
    }
    for (command, dir) in [
        ("git commit -m x", tree),
        ("cd sub && git commit -m x", "C:/work/tree/sub"),
        (r"cd D:\second && git commit -m x", "D:/second"),
        (r"git -C ..\other commit -m x", "C:/work/other"),
    ] {
        let commit = super::git_commit(&commands_of(command), tree);
        assert_eq!(commit.unwrap().dir, dir, "{command}");
    }
}

#[test]
fn a_path_from_one_slash_or_backslash_starts_at_the_root_of_the_windows_volume_it_is_named_on() {
    for (dir, root) in [
        (r"C:\work\tree\src", "C:"),
        ("d:/work", "D:"),
        (r"\\?\C:\work", "C:"),
        (r"\\host\share\work\tree", "//host/share"),
        ("//host/share", "//host/share"),
        (r"\\?\UNC\host\share\work", "//host/share"),
    ] {
        for (path, below) in [
            (r"\second\a.rs", "/second/a.rs"),
            ("/second/a.rs", "/second/a.rs"),
            (r"\second/.\b\..\a.rs", "/second/a.rs"),
            (r"/..\second", "/second"),
            (r"\", "/"),
            ("/", "/"),
        ] {
            let resolved = super::paths::resolve(path, dir).unwrap();
            assert_eq!(resolved, format!("{root}{below}"), "{path} from {dir}");
            let again = super::paths::resolve(&resolved, dir);
            assert_eq!(again.as_deref(), Some(&*resolved), "{path} from {dir}");
        }
    }
    // Two begin a share, or name nothing on this volume.
    for (path, resolved) in [
        (r"\\other\share\a", "//other/share/a"),
        ("//other/share/a", "//other/share/a"),
        (r"\\other", "/other"),
        ("//other", "/other"),
    ] {
        let given = super::paths::resolve(path, r"C:\work");
        assert_eq!(given.as_deref(), Some(resolved), "{path}");
    }
}

#[test]
fn what_a_command_names_from_the_root_of_its_windows_volume_is_classed_and_committed_there() {
    for (volume, elsewhere) in [("C:", "D:"), ("//host/share", "//host/other")] {
        let tree = format!("{volume}/work/tree");
        let dir = format!("{tree}/src");
        let trees = [tree.clone(), format!("{elsewhere}/work/second")];
        for (command, class) in [
            (r"cat \work\tree\spec\a.yaml", Class::Spec),
            ("cat /work/tree/spec/a.yaml", Class::Spec),
            (r"cat \work\tree\a.rs", Class::Code),
            (r"cd \work\tree && cat spec/a.yaml", Class::Spec),
            (r"cat \spec\a.yaml", Class::Other),
            // The tree of that name lies on the other volume.
            ("cat /work/second/spec/a.yaml", Class::Other),
        ] {
            let read = shell_reads(command, &dir, &trees);
            assert_eq!(read, [class], "{command} from {dir}");
        }
        for (command, at) in [
            (r"git -C \work\second commit -m x", "/work/second"),
            ("git -C /work/second commit -m x", "/work/second"),
            (r"cd \work && git -C second commit -m x", "/work/second"),
            (r"git -C \work -C tree commit -m x", "/work/tree"),
        ] {
            let commit = super::git_commit(&commands_of(command), &dir).unwrap();
            assert_eq!(commit.dir, format!("{volume}{at}"), "{command} from {dir}");
        }
    }
}

#[test]
fn a_share_is_kept_however_often_a_path_on_it_is_resolved_again() {
    let mut dir = r"\\host\share\work\tree".to_owned();
    for (to, reached) in [
        ("sub", "//host/share/work/tree/sub"),
        (r"..\.", "//host/share/work/tree"),
        ("../../../../..", "//host/share/"),
        ("..", "//host/share/"),
        ("second/tree", "//host/share/second/tree"),
        ("//other/share/a", "//other/share/a"),
        ("D:/a", "D:/a"),
        ("//?/UNC/host/share/a", "//host/share/a"),
    ] {
        dir = super::paths::resolve(to, &dir).unwrap();
        assert_eq!(dir, reached, "{to}");
        assert_eq!(super::paths::resolve(".", &dir).unwrap(), reached);
        assert_eq!(super::paths::resolve(&dir, &dir).unwrap(), reached);
    }
    let tree = r"\\?\UNC\host\share\work\tree";
    for (command, dir) in [
        (
            "cd sub && cd .. && git commit -m x",
            "//host/share/work/tree",
        ),
        ("cd ../../.. && cd .. && git commit -m x", "//host/share/"),
        (
            "cd ../.. && git -C second -C sub commit -m x",
            "//host/share/second/sub",
        ),
        (
            "cd sub && git -C ../../other commit -m x",
            "//host/share/work/other",
        ),
    ] {
        let commit = super::git_commit(&commands_of(command), tree);
        assert_eq!(commit.unwrap().dir, dir, "{command}");
    }
}

#[test]
fn a_file_on_a_share_is_classed_by_the_tree_that_holds_it_and_by_none_above_the_share() {
    for tree in [
        "//host/share",
        "//host/share/",
        r"\\host\share",
        r"\\?\UNC\host\share",
    ] {
        let trees = [tree.to_owned(), "/host/share".to_owned()];
        for (path, dir, class) in [
            ("spec/a.yaml", "//host/share", Some(Class::Spec)),
            ("../../spec/a.yaml", "//host/share/src", Some(Class::Spec)),
            (
                "//host/share/src/a.rs",
                r"\\host\share\spec",
                Some(Class::Code),
            ),
            ("//host/other/spec/a.yaml", "//host/share", None),
            ("//HOST", "/", None),
        ] {
            let classed = super::class_in(path, dir, &trees);
            assert_eq!(classed, class, "{path} from {dir} in {tree}");
        }
        let read = shell_reads(
            "cd src && cd .. && cat spec/a.yaml",
            "//host/share",
            &trees[..1],
        );
        assert_eq!(read, [Class::Spec], "{tree}");
    }
}

#[test]
fn a_path_no_windows_volume_holds_keeps_its_plain_meaning() {
    for (path, dir, resolved) in [
        ("//work//tree/a.rs", "/other", "/work/tree/a.rs"),
        ("///work/a.rs", "/other", "/work/a.rs"),
        ("../..", "/work", "/"),
        (r"/a\b/c", "/work", r"/a\b/c"),
        (r"c\d", r"/a\b", r"/a\b/c\d"),
        (r"\a", "/work", r"/work/\a"),
        (r"\\a", "/work", r"/work/\\a"),
        ("//", "/work", "/"),
    ] {
        let given = super::paths::resolve(path, dir);
        assert_eq!(given.as_deref(), Some(resolved), "{path} from {dir}");
    }
    let trees = ["/work/tree".to_owned()];
    let class = super::class_in("//work/tree/spec/a.yaml", "/", &trees);
    assert_eq!(class, Some(Class::Spec));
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
    for none in ["TOKEN=hunter2", "TOKEN='hunter 2'", r#""TOKEN=hunter2""#] {
        assert_eq!(programs(none), Vec::<String>::new(), "{none}");
    }
    for quoted in [
        r#"NOTE="private draft" cargo test"#,
        "TZ=UTC NOTE='private draft' MORE=1 cargo test",
        r#"NOTE=private" draft" cargo test"#,
        r#"NOTE+="private draft" cargo test"#,
        r#"NOTE[0]="private draft" cargo test"#,
    ] {
        assert_eq!(programs(quoted), ["cargo"], "{quoted}");
    }
    assert_eq!(
        programs("cat <<EOF\nrm -rf /\nEOF\n\"my tool\" x"),
        ["cat", "my tool"]
    );
}
