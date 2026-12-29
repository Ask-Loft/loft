//! An input four times as large, located in less than eight times the time. Time that grows
//! linearly with the input takes about four times as long, and time that grows with the square of
//! its depth sixteen times; the bound lies between the two. Each file but Go's nests its tests in
//! what is not a test, so that the tests it locates grow with the input. Go's subtests lie in one
//! test, `TestDeep`, which holds every level of its file. Each line of Python is indented as deep
//! as it lies, so its file takes twice the tests nested twice as deep to grow four times.

use std::fmt::{self, Write as _};
use std::thread;
use std::time::{Duration, Instant};

use loftspec::inspect::trace::ParsedFile;

use super::super::{Grammar, script};
use super::locate;

/// The stack each measurement runs on, wide enough that how deep a file nests never decides
/// whether it is read: only its time is measured here. A test's canonical text is read by a
/// recursion as deep as the test's syntax nests, and Go's `TestDeep` holds every level of its file.
const STACK: usize = 64 * 1024 * 1024;

/// Requires that `timed` takes less than eight times as long at four times `small` as at `small`.
///
/// Other work on the machine can only lengthen a run, so the shortest runs count: of five at the
/// small size, and of as many at the large one as it takes to keep the bound, up to five.
fn assert_growth(small: usize, timed: impl Fn(usize) -> Duration + Send + 'static) {
    let large = small * 4;
    let (least, most) = thread::Builder::new()
        .name("growth".to_owned())
        .stack_size(STACK)
        .spawn(move || {
            let least = (0..5).map(|_| timed(small)).min().expect("five runs");
            let mut most = Duration::MAX;
            for _ in 0..5 {
                most = most.min(timed(large));
                if most < least * 8 {
                    break;
                }
            }
            (least, most)
        })
        .expect("the thread starts")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        most < least * 8,
        "{small} took {least:?} and {large} took {most:?}"
    );
}

/// How long `locate` takes over `file(n)`, the file at `path`, which must parse without an error;
/// `check` then reads what was located there.
fn located(
    path: &'static str,
    file: impl Fn(usize) -> String + Send + 'static,
    check: impl Fn(usize, &ParsedFile) + Send + 'static,
) -> impl Fn(usize) -> Duration + Send + 'static {
    move |n| {
        let text = file(n);
        let start = Instant::now();
        let parsed = locate(path, &text).expect("a grammar parses the file");
        let elapsed = start.elapsed();
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        check(n, &parsed);
        elapsed
    }
}

/// What `line` writes for each number below `n`, in order.
fn lines(n: usize, line: impl Fn(&mut String, usize) -> fmt::Result) -> String {
    let mut text = String::new();
    for at in 0..n {
        line(&mut text, at).expect("a string takes any text");
    }
    text
}

/// The name and the first line of the last test `parsed` holds.
fn last(parsed: &ParsedFile) -> (&str, usize) {
    let test = parsed.tests.last().expect("a test is located");
    (test.name.as_str(), test.lines.first)
}

#[test]
fn four_times_the_javascript_tests_in_blocks_four_times_as_deep_are_located_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let tests = lines(n, |text, at| writeln!(text, "test(\"t{at}\", f);"));
        format!("{}{tests}{}", "{\n".repeat(n), "}\n".repeat(n))
    };
    let check = |n: usize, parsed: &ParsedFile| {
        assert_eq!(parsed.tests.len(), n);
        assert_eq!(last(parsed), (format!("t{}", n - 1).as_str(), 2 * n));
    };
    assert_growth(500, located("deep.test.js", file, check));
}

#[test]
fn a_javascript_registration_curried_through_parentheses_four_times_as_deep_is_located_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let (open, close) = ("(".repeat(n), ")".repeat(n));
        format!("{open}test(\"x\"){close}(fn);\n")
    };
    assert_eq!(file(2), concat!(r#"((test("x")))(fn);"#, "\n"));
    let check = |_: usize, parsed: &ParsedFile| {
        let [test] = parsed.tests.as_slice() else {
            panic!("one test expected, {} located", parsed.tests.len());
        };
        assert_eq!(test.name, "x");
        // The call around the parentheses supplies the body, so the test is not unfinished.
        assert!(!test.lines.on_demand);
    };
    assert_growth(3_000, located("deep.test.js", file, check));
}

/// The comparison of tests of one name costs little beside parsing the file, so the rules that
/// find the tests are timed over a file already parsed: timed whole, sixteen times the comparison
/// is still lost in four times the parse at any size a test can afford.
#[test]
fn four_times_the_javascript_tests_of_one_name_are_located_in_less_than_eight_times_the_time() {
    let timed = |n: usize| {
        let text = "it(\"s\");\n".repeat(n);
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&Grammar::JavaScript.language())
            .expect("the grammar loads");
        let tree = parser.parse(&text, None).expect("the file parses");
        let start = Instant::now();
        let found = script::tests(tree.root_node(), &text);
        let elapsed = start.elapsed();
        // None lies within another, so every one of them is a test.
        assert_eq!(found.len(), n);
        elapsed
    };
    assert_growth(8_000, timed);
}

#[test]
fn four_times_the_rust_tests_with_an_attribute_in_modules_four_times_as_deep_are_located_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let open = lines(n, |text, at| writeln!(text, "mod m{at} {{"));
        let tests = lines(n, |text, at| writeln!(text, "#[ignore]\nfn t{at}() {{}}"));
        format!("{open}{tests}{}", "}\n".repeat(n))
    };
    let check = |n: usize, parsed: &ParsedFile| {
        assert_eq!(parsed.tests.len(), n);
        assert!(parsed.tests.iter().all(|test| test.lines.on_demand));
        // The last test starts at its attribute.
        assert_eq!(last(parsed), (format!("t{}", n - 1).as_str(), 3 * n - 1));
    };
    assert_growth(500, located("deep.rs", file, check));
}

#[test]
fn four_times_the_function_signatures_without_a_body_in_one_rust_macro_are_read_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let signatures = lines(n, |text, at| write!(text, "fn t{at} , "));
        format!("m! {{ {signatures}}}\n")
    };
    // No signature reaches a body, so none of them is a test.
    let check = |_: usize, parsed: &ParsedFile| assert_eq!(parsed.tests.len(), 0);
    assert_growth(4_000, located("deep.rs", file, check));
}

/// A lookup of each definition's parent, a walk down from the root of the file as long as the
/// definition lies deep, passes too: a Python definition is indented as deep as it lies, so the
/// walks together cost no more than the file's length. Only the `disallowed-methods` of
/// `clippy.toml` keep such a lookup out of `python.rs`.
#[test]
fn a_python_file_four_times_as_long_with_twice_the_tests_with_a_decorator_in_if_blocks_twice_as_deep_is_located_in_less_than_eight_times_the_time()
 {
    // Every line is indented as deep as it lies, so `k` tests nested `k` deep make a file about
    // `k` squared long: the file of length `n` holds the square root of `n` tests at that depth.
    let file = |n: usize| {
        let k = n.isqrt();
        let open = lines(k, |text, at| writeln!(text, "{}if flag:", " ".repeat(at)));
        let indent = " ".repeat(k);
        let tests = lines(k, |text, at| {
            writeln!(text, "{indent}@skip\n{indent}def t{at}(): pass")
        });
        format!("{open}{tests}")
    };
    let check = |n: usize, parsed: &ParsedFile| {
        let k = n.isqrt();
        assert_eq!(parsed.tests.len(), k);
        assert!(parsed.tests.iter().all(|test| test.lines.on_demand));
        // The last test starts at its decorator.
        assert_eq!(last(parsed), (format!("t{}", k - 1).as_str(), 3 * k - 1));
    };
    assert_eq!(file(160_000).len() * 10 / file(40_000).len(), 38);
    assert_growth(40_000, located("deep.py", file, check));
}

#[test]
fn four_times_the_go_subtests_in_blocks_four_times_as_deep_are_located_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let runs = lines(n, |text, at| writeln!(text, "t.Run(\"t{at}\", f)"));
        let (open, close) = ("{\n".repeat(n), "}\n".repeat(n));
        format!("package p\nfunc TestDeep(t *testing.T) {{\n{open}{runs}{close}}}\n")
    };
    let check = |n: usize, parsed: &ParsedFile| {
        assert_eq!(parsed.tests.len(), n + 1);
        assert_eq!(last(parsed), (format!("t{}", n - 1).as_str(), 2 * n + 2));
    };
    assert_growth(500, located("deep_test.go", file, check));
}

#[test]
fn four_times_the_java_tests_in_interfaces_four_times_as_deep_are_located_in_less_than_eight_times_the_time()
 {
    let file = |n: usize| {
        let open = lines(n, |text, at| writeln!(text, "interface I{at} {{"));
        let methods = lines(n, |text, at| {
            writeln!(text, "@Disabled default void t{at}() {{}}")
        });
        format!("{open}{methods}{}", "}\n".repeat(n))
    };
    let check = |n: usize, parsed: &ParsedFile| {
        assert_eq!(parsed.tests.len(), n);
        assert!(parsed.tests.iter().all(|test| test.lines.on_demand));
        assert_eq!(last(parsed), (format!("t{}", n - 1).as_str(), 2 * n));
    };
    assert_growth(500, located("Deep.java", file, check));
}
