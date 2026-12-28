//! A test file whose syntax nests deeply, located on a thread with the stack of 1 MiB that Windows
//! gives a program's main thread, so that how deep a file may nest does not depend on the platform.

use std::thread;

use loftspec::inspect::trace::LocatedTest;

use super::locate;

/// The stack Windows gives a program's main thread, on which `loft reconcile` may parse a file.
const MAIN_THREAD_STACK: usize = 1024 * 1024;

/// The one test named `deep` in `source`, the file at `path`, located on a thread with a stack of
/// 1 MiB in a file that parses without an error.
fn the_deep_test(path: &'static str, source: String) -> LocatedTest {
    let parsed = thread::Builder::new()
        .name("deep".to_owned())
        .stack_size(MAIN_THREAD_STACK)
        .spawn(move || locate(path, &source))
        .expect("the thread starts")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        .unwrap_or_else(|| panic!("no grammar parses {path}"));
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    let [test] = <[LocatedTest; 1]>::try_from(parsed.tests)
        .unwrap_or_else(|tests| panic!("one test expected, {} located", tests.len()));
    assert_eq!(test.name, "deep");
    test
}

/// `1` within `depth` pairs of parentheses, as written and as its canonical text spaces it.
fn parenthesized(depth: usize) -> (String, String) {
    (
        format!("{}1{}", "(".repeat(depth), ")".repeat(depth)),
        format!("{}1{}", "( ".repeat(depth), " )".repeat(depth)),
    )
}

#[test]
fn a_rust_test_whose_parentheses_nest_12000_deep_is_located_on_a_1_mib_stack() {
    let (written, spaced) = parenthesized(12_000);
    let test = the_deep_test(
        "deep.rs",
        format!("fn deep() {{\n    let _ = {written};\n}}\n"),
    );
    assert_eq!((test.lines.first, test.lines.last), (1, 3));
    assert_eq!(
        test.canonical,
        format!("fn deep ( ) {{ let _ = {spaced} ; }}")
    );
}

#[test]
fn a_javascript_test_registered_through_8000_modifiers_is_located_on_a_1_mib_stack() {
    const DEPTH: usize = 8_000;
    // The skip lies at the far end of the chain, so it must be carried through every modifier.
    let (written, spaced) = (".only".repeat(DEPTH - 1), " . only".repeat(DEPTH - 1));
    let source = format!("test.skip{written}(\"deep\", () => {{}});\n");
    let test = the_deep_test("deep.test.js", source);
    assert_eq!((test.lines.first, test.lines.last), (1, 1));
    assert!(test.lines.on_demand);
    let canonical = format!("test . skip{spaced} ( \"deep\" , ( ) => {{ }} )");
    assert_eq!(test.canonical, canonical);
}

#[test]
fn a_python_test_whose_brackets_nest_12000_deep_is_located_on_a_1_mib_stack() {
    let (written, spaced) = parenthesized(12_000);
    let test = the_deep_test("deep.py", format!("def deep():\n    x = {written}\n"));
    assert_eq!((test.lines.first, test.lines.last), (1, 2));
    // The line that starts outside any bracket keeps its break and indentation; none is written
    // inside the brackets, however many are open.
    assert_eq!(test.canonical, format!("def deep ( ) :\n    x = {spaced}"));
}
