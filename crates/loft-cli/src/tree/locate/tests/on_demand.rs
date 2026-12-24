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
    "##;
    assert_eq!(marked("a.rs", source), ["live", "slow", "generated"]);
}

#[test]
fn script_skip_and_todo_modifiers_can_be_chained_but_skip_if_is_conditional() {
    for path in ["a.ts", "a.tsx", "a.js"] {
        let source = r#"
            test.skip.each(rows)("table", row => row);
            it.concurrent.todo("later");
            (describe.skip)("suite", () => {});
            test.skipIf(flag)("conditional", () => {});
            // test.skip("comment")
            test("ordinary", () => { test.skip(flag); return ".todo"; });
        "#;
        assert_eq!(marked(path, source), ["table", "later", "suite"]);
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
# @unittest.skip
@pytest.mark.skipif(flag)
@unittest.skipUnless(flag, "off")
def ordinary(): pytest.skip("@pytest.mark.skip")
"#;
    assert_eq!(marked("a.py", source), ["Live", "slow", "other"]);
}

#[test]
fn java_uses_only_unconditional_junit_annotations() {
    let source = r#"
        @Ignore class Live {
            @Test @org.junit.jupiter.api.Disabled("slow") void slow() {}
            // @Disabled
            @DisabledIf("flag") void ordinary() { String s = "@Ignore"; }
        }
    "#;
    assert_eq!(marked("A.java", source), ["Live", "slow"]);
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
