//! Only an unconditional declaration on the located test marks it on demand.

use super::locate;

fn marked(path: &str, source: &str) -> Vec<String> {
    let parsed = locate(path, source).unwrap();
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    assert!(!parsed.tests.is_empty(), "no tests located in {path}");
    parsed
        .tests
        .into_iter()
        .filter(|test| test.lines.on_demand)
        .map(|test| test.name)
        .collect()
}

#[test]
fn rust_uses_the_ignore_attribute_on_a_function_or_macro_test() {
    let source = r##"
        #[ignore = "network"] // reason
        #[test] fn live() {}
        #[test] #[ignore] fn slow() {}
        proptest! { #[ignore] fn generated(x in 0..5) {} }
        // #[ignore]
        #[cfg_attr(unix, ignore)] fn conditional() { let s = "#[ignore]"; }
        #[other::ignore] fn other() {}
        #[test] #[r#ignore] fn raw() {}
        proptest! { #[r#ignore = "network"] fn raw_generated(x in 0..5) {} }
    "##;
    assert_eq!(
        marked("a.rs", source),
        ["live", "slow", "generated", "raw", "raw_generated"]
    );
}

#[test]
fn script_skip_and_todo_modifiers_can_be_chained_but_skip_if_is_conditional() {
    for path in ["a.ts", "a.tsx", "a.js"] {
        let source = r#"
            test.skip.each(rows)("table", row => row);
            it.concurrent.todo("later");
            (describe.skip)("suite", () => {});
            test.skipIf(flag)("conditional", () => {});
            test("disabled", { skip: true }, fn);
            it("live", /* options */ { "skip": "network" }, fn);
            test("pending", { todo: true }, fn);
            test("flag", { skip: flag }, fn);
            test("runs", { skip: false, todo: "" }, fn);
            test("override", { skip: true, ...options }, fn);
            test("dynamic", { todo: true, [key]: false }, fn);
            test("reset", { skip: true, skip: false }, fn);
            test("escaped", { skip: true, sk\u0069p: false }, fn);
            test("unrelated", { skip: true, ["timeout"]: 10 }, fn);
            it("last", async () => {}, { skip: true });
            test("lastIf", fn, { skip: flag });
            test("accessor", { skip: true, get timeout() { return 100 } }, fn);
            test("numeric", { skip: true, 0: false }, fn);
            test("unknown", { skip: true, get skip() { return flag } }, fn);
            // test.skip("comment")
            test("ordinary", () => { test.skip(flag); return ".todo"; });
        "#;
        assert_eq!(
            marked(path, source),
            [
                "table",
                "later",
                "suite",
                "disabled",
                "live",
                "pending",
                "unrelated",
                "last",
                "accessor",
                "numeric"
            ]
        );
    }
}

#[test]
fn script_registration_with_only_a_name_is_unfinished() {
    let source = r#"
        it("pending");
        test("comment" /* no callback */);
        test("comma",);
        test.each(rows)("table");
        test("spread", ...args);
        test("callback", () => {});
        test("options", options);
        test.each(rows)("row", fn);
        test("curried")(fn);
        (test("grouped"))(fn);
    "#;
    for path in ["a.js", "a.ts", "a.tsx"] {
        let parsed = locate(path, source).unwrap();
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        assert_eq!(parsed.tests.len(), 10);
        let pending: Vec<_> = parsed
            .tests
            .iter()
            .filter(|test| test.lines.on_demand)
            .map(|test| test.name.as_str())
            .collect();
        assert_eq!(pending, ["pending", "comment", "comma", "table"]);
    }
}

#[test]
fn typescript_type_annotations_do_not_change_skip_options() {
    for path in ["a.ts", "a.tsx"] {
        let source = r#"
          test("options", { skip: true } as const, fn);
          test("value", { skip: true as const }, fn);
          test("checked", ({ todo: "later" } satisfies Options), fn);
          test("unknown", { skip: flag as boolean }, fn);
        "#;
        assert_eq!(marked(path, source), ["options", "value", "checked"]);
    }
}

#[test]
fn python_uses_only_unconditional_skip_decorators() {
    let source = r#"
@unittest.skip("live")
class Live: pass
@pytest.mark.skip
def slow(): pass
@pytest.mark.skip(reason="other")
def other(): pass
@pytest .mark.skip(reason="live")
def spaced(): pass
@(pytest.mark.skip)
def grouped(): pass
@(pytest.mark).skip(reason="live")
def nested(): pass
@other().mark.skip
def unrelated(): pass
# @unittest.skip
@pytest.mark.skipif(flag)
@unittest.skipUnless(flag, "off")
def ordinary(): pytest.skip("@pytest.mark.skip")
"#;
    assert_eq!(
        marked("a.py", source),
        ["Live", "slow", "other", "spaced", "grouped", "nested"]
    );
}

#[test]
fn short_skip_names_match_even_when_imported_from_another_library() {
    let python = r"
from testutil import skip, mark
@skip
def bare(): pass
@mark.skip
def short(): pass
@mark.skipif(flag)
def conditional(): pass
@util.skip
def unrelated(): pass
";
    let java = r#"
        import testutil.*;
        class Tests {
            @Ignore void ignored() {}
            @Disabled void disabled() {}
            @DisabledIf("flag") void conditional() {}
        }
    "#;
    assert_eq!(marked("a.py", python), ["bare", "short"]);
    assert_eq!(marked("A.java", java), ["ignored", "disabled"]);
}

#[test]
fn java_uses_only_unconditional_junit_annotations() {
    let source = r#"
        @Ignore class Live {
            @Test @org.junit.jupiter.api.Disabled("slow") void slow() {}
            @org.junit.jupiter.api./* QA */Disabled void commented() {}
            // @Disabled
            @DisabledIf("flag") void ordinary() { String s = "@Ignore"; }
        }
    "#;
    assert_eq!(marked("A.java", source), ["Live", "slow", "commented"]);
}

#[test]
fn go_skip_calls_are_runtime_decisions() {
    let source = r#"package demo
func TestLive(t *testing.T) {
    // t.Skip()
    t.Run("live", func(t *testing.T) { t.Skip("offline") })
}
"#;
    assert_eq!(marked("a.go", source), Vec::<String>::new());
}
