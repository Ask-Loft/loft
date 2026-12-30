use super::*;
use crate::yard::session::consult::{Class, class_of, commands_of};
fn work(line: &str) -> Option<&'static str> {
    shell_work(&commands_of(line), "/tree", |path, dir| {
        if class_of(path, dir, &["/tree".to_owned()]) == Class::Other {
            Target::Outside
        } else {
            Target::Local
        }
    })
}

#[test]
fn only_a_potential_writer_calls_for_comparison() {
    for line in [
        "cat a | grep b",
        "echo hello && pwd",
        "printf hello >&2",
        "cd src && ls",
        "git diff -- src",
        "sed -n '1p' file",
    ] {
        assert_eq!(work(line), None, "{line}");
    }
    assert_eq!(work("loft check"), Some("busy"));
    for line in ["cargo fmt", "cargo test", "npm run build"] {
        assert_eq!(work(line), Some("check"), "{line}");
    }
    for line in [
        "git apply patch",
        "python3 - <<'PY'\nprint(2)\nPY\ncargo fmt && cargo test",
    ] {
        assert_eq!(work(line), Some("compare"), "{line}");
    }
}

#[test]
fn git_operations_that_rewrite_the_tree_leave_only_explicit_writes() {
    for op in [
        "commit",
        "checkout",
        "switch",
        "merge",
        "rebase",
        "reset",
        "restore",
        "stash",
        "pull",
        "cherry-pick",
        "revert",
        "am",
    ] {
        assert_eq!(
            work(&format!("python edit.py && git -C src {op}")),
            Some("busy")
        );
        assert_eq!(work(&format!("cat > file && git {op}")), Some("explicit"));
    }
}

#[test]
fn explicit_shell_writes_require_a_literal_target_in_the_tree() {
    for line in [
        "sed -i 's/a/b/' src/a",
        "sed -i '' -e 's/a/b/' a",
        "cat | tee -a file",
        "cat >>log",
        "cat > 'a file' <<EOF\nx\nEOF",
        "cd src && cat > ../x",
    ] {
        assert_eq!(work(line), Some("write"), "{line}");
    }
    for line in [
        "cat 2>/dev/null",
        "cat > /dev/null",
        "cat >&2",
        "cat 2>&1",
        "cat '>' file",
        r"cat \> file",
        "cat <<EOF\nsed -i x file > file\nEOF",
        "cat > ../out",
        "tee /tmp/out",
        "cd .. && cat > file",
        "cd && echo > file",
        "cat > /dev/null 2>&1",
        "cat > NuL",
        "cat 2>& 1",
        "cat > >(head)",
        "cat 2> >(grep error)",
        "sed 's/-i/b/' a",
        "cat > .yard/file",
    ] {
        assert_eq!(work(line), None, "{line}");
    }
}

#[test]
fn a_redirection_can_touch_its_operand_or_the_word_before_it() {
    for line in [
        "printf x>out",
        r#"printf x >"a file""#,
        "cat>>file",
        "cat >>'a file'",
    ] {
        assert_eq!(work(line), Some("write"), "{line}");
    }
    for line in ["printf 'x>out'", r"printf x\>out", "cat '>>a file'"] {
        assert_eq!(work(line), None, "{line}");
    }
}

#[test]
fn a_reader_running_another_program_or_writing_an_output_needs_comparison() {
    for line in [
        "find src -type f -exec python3 rewrite.py {} +",
        "sort -o result input",
        "find . -delete",
        "sed -Ei s/a/b/ file",
        "yq -i . file",
        "awk -i inplace 1 file",
    ] {
        assert_eq!(work(line), Some("compare"), "{line}");
    }
}

#[test]
fn expanding_writes_need_comparison_and_quoted_brackets_are_literal() {
    for line in [
        "sed -i s/a/b/ src/*.rs",
        "tee $F",
        "cat > \"$OUT\"",
        "cd $HOME && cat > f",
    ] {
        assert_eq!(work(line), Some("compare"), "{line}");
    }
    assert_eq!(work("cat > 'app/[id]/page.tsx'"), Some("write"));
}

#[test]
fn setup_and_common_wrappers_do_not_make_a_checker_an_edit() {
    for line in [
        "set -e; cargo fmt",
        "timeout 120 cargo fmt",
        "env CI=1 npx prettier --write .",
        "time cargo test",
        "nice cargo test",
    ] {
        assert_eq!(work(line), Some("check"), "{line}");
    }
}

#[test]
fn a_lookup_and_a_wrapper_that_changes_directory_supply_no_direct_evidence() {
    assert_eq!(work("command -v cargo"), None);
    assert_eq!(work("env --chdir=/tmp tee result"), Some("compare"));
}

#[test]
fn a_wrapped_check_survives_an_ignored_output() {
    let command = "timeout 120 cargo test > ignored.log";
    assert_eq!(work(command), Some("write"));
    let names = crate::yard::session::consult::programs(&commands_of(command));
    assert!(names.iter().any(|program| program == "cargo"));
}

#[test]
fn a_positional_output_makes_uniq_a_possible_writer() {
    assert_eq!(work("uniq in out"), Some("compare"));
    assert_eq!(work("uniq -f 1 in"), None);
}

#[test]
fn an_expansion_before_the_operator_leaves_a_literal_target() {
    assert_eq!(work(r#"printf '%s' "$value">result"#), Some("write"));
    assert_eq!(work(r#"printf '%s' "$value">"$result""#), Some("compare"));
}

#[test]
fn comparison_operators_are_never_direct_writes() {
    for line in ["(( n>0 ))", "echo $(( a>b ))", "[[ x>y ]]", "[[ x > y ]]"] {
        assert_ne!(work(line), Some("write"), "{line}");
    }
}

#[test]
fn script_and_git_output_modes_are_possible_writers() {
    for line in [
        r#"awk '{print > "out"}' in"#,
        "sed 'w file' in",
        "sed 's/a/b/w result' in",
        "sort -uo result input",
        "git format-patch -1",
        "git diff --output=f",
        "git archive -o out HEAD",
    ] {
        assert_eq!(work(line), Some("compare"), "{line}");
    }
}

#[test]
fn an_unquoted_home_directory_asks_for_comparison_without_direct_credit() {
    for command in [
        "cat > ~/repo/a.rs",
        "echo x>>~/repo/a",
        "sed -i s/x/y/ ~/repo/a",
        "cd ~/repo && cat > a",
    ] {
        assert_eq!(work(command), Some("compare"), "{command}");
    }
    assert_eq!(work("cat > backup~"), Some("write"));
}

#[test]
fn shell_control_flow_does_not_make_a_lone_checker_a_writer() {
    for line in [
        "if [[ -f Cargo.toml ]]; then cargo fmt; fi",
        "cargo fmt || exit 1",
        "if ! cargo fmt --check; then cargo fmt; fi",
        "for f in a b; do cargo fmt; done",
        "! cargo fmt",
    ] {
        assert_eq!(work(line), Some("check"), "{line}");
        assert!(
            programs(&commands_of(line))
                .iter()
                .any(|name| name == "cargo")
        );
    }
    assert_eq!(work("if test -f a; then script; fi"), Some("compare"));
    assert_eq!(work("if true; then tee a; fi"), Some("write"));
    assert_eq!(work("'if' cargo fmt"), Some("compare"));
}
