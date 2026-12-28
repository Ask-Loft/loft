//! A test file whose syntax nests deeply, located on a thread with the stack of 1 MiB that Windows
//! gives a program's main thread, so that how deep a file may nest does not depend on the platform.

use std::thread;

use loftspec::inspect::trace::{LocatedTest, ParsedFile};

use super::locate;

/// The stack Windows gives a program's main thread, on which `loft reconcile` may parse a file.
const MAIN_THREAD_STACK: usize = 1024 * 1024;

/// What the locator gives for `text`, the file at `path`, parsed on a thread with a stack of 1 MiB.
fn located_on_a_small_stack(path: &'static str, text: String) -> ParsedFile {
    thread::Builder::new()
        .name("deep".to_owned())
        .stack_size(MAIN_THREAD_STACK)
        .spawn(move || locate(path, &text))
        .expect("the thread starts")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        .unwrap_or_else(|| panic!("no grammar parses {path}"))
}

/// The one test `parsed` holds, in a file that parses without an error.
fn only_test(parsed: &ParsedFile) -> &LocatedTest {
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    let [test] = parsed.tests.as_slice() else {
        panic!("one test expected, {} located", parsed.tests.len());
    };
    test
}

#[test]
fn a_rust_test_whose_parentheses_nest_12000_deep_is_located_on_a_1_mib_stack() {
    const DEPTH: usize = 12_000;
    let (open, close) = ("(".repeat(DEPTH), ")".repeat(DEPTH));
    let source = format!("fn deep() {{\n    let _ = {open}1{close};\n}}\n");
    let parsed = located_on_a_small_stack("deep.rs", source);
    let test = only_test(&parsed);
    assert_eq!(test.name, "deep");
    assert_eq!((test.lines.first, test.lines.last), (1, 3));
    let (open, close) = ("( ".repeat(DEPTH), " )".repeat(DEPTH));
    assert_eq!(
        test.canonical,
        format!("fn deep ( ) {{ let _ = {open}1{close} ; }}")
    );
}

#[test]
fn a_javascript_test_registered_through_8000_modifiers_is_located_on_a_1_mib_stack() {
    const DEPTH: usize = 8_000;
    // The skip lies at the far end of the chain, so it must be carried through every modifier.
    let only = ".only".repeat(DEPTH - 1);
    let source = format!("test.skip{only}(\"deep\", () => {{}});\n");
    let parsed = located_on_a_small_stack("deep.test.js", source);
    let test = only_test(&parsed);
    assert_eq!(test.name, "deep");
    assert_eq!((test.lines.first, test.lines.last), (1, 1));
    assert!(test.lines.on_demand);
    let only = " . only".repeat(DEPTH - 1);
    assert_eq!(
        test.canonical,
        format!("test . skip{only} ( \"deep\" , ( ) => {{ }} )")
    );
}

#[test]
fn a_python_test_whose_brackets_nest_12000_deep_is_located_on_a_1_mib_stack() {
    const DEPTH: usize = 12_000;
    let (open, close) = ("(".repeat(DEPTH), ")".repeat(DEPTH));
    let source = format!("def deep():\n    x = {open}1{close}\n");
    let parsed = located_on_a_small_stack("deep.py", source);
    let test = only_test(&parsed);
    assert_eq!(test.name, "deep");
    assert_eq!((test.lines.first, test.lines.last), (1, 2));
    // The line that starts outside any bracket keeps its break and indentation; none is written
    // inside the brackets, however many are open.
    let (open, close) = ("( ".repeat(DEPTH), " )".repeat(DEPTH));
    assert_eq!(
        test.canonical,
        format!("def deep ( ) :\n    x = {open}1{close}")
    );
}
