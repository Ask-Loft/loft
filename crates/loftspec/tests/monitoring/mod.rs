//! The monitoring declaration (the Feature Group "Monitoring"): what `spec/berth.yaml` is read
//! as, each departure from its shape, refused at its line and column, and what keeps a binding of
//! one that reads from applying, which the linter reports.

mod bindings;
mod choices;
mod declaration;
mod fit;
mod lint;
mod names;
mod publish;
mod tree;

use std::fmt::Display;

use loftspec::base::monitoring::Declaration;
use loftspec::codec::read_declaration;

use crate::common::merge::with;

/// A declaration that holds every field the Format defines.
const EXAMPLE: &str = "\
sources:
  - name: shelf-server.eu_1
  - name: shelf-worker
events:
  - name: http_request
    dimensions:
      - route
      - status
    measures:
      - name: duration_ms
      - name: response_bytes
  - name: search
    dimensions:
      - outcome
      - country
    measures:
      - name: results_count
    text: true
  - name: worker_started
bindings:
  - name: slow_pages
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: share_over
    measure: duration_ms
    threshold: 500
    window: 1h
    minimumSample: 200
    sources:
      - shelf-server.eu_1
    reads:
      - dimension: route
        is:
          - lists
          - lists/shared
      - dimension: status
        not:
          - 4xx
          - 503
  - name: failed_searches
    qualityAttribute: 00000000-0000-7000-8000-00000000000d
    event: search
    reading: share
    window: 24h
    reads:
      - dimension: country
        not:
          - \"\"
    counts:
      - dimension: outcome
        is:
          - failed
          - timeout
  - name: page_latency
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: p95
    measure: duration_ms
    window: 6h
";

/// A small declaration without bindings.
const DECLARED: &str = "\
sources:
  - name: shelf-server
events:
  - name: search
    dimensions:
      - outcome
    measures:
      - name: duration_ms
";

/// A lint configuration, which a tree may hold beside its declaration.
const LINT: &str = "rules:\n  - rule: SH-002\n    enabled: false\n";

/// The declaration that `text` holds.
#[track_caller]
fn read(text: &str) -> Declaration {
    read_declaration(text.as_bytes()).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

/// `names` as an error lists them, such as "`1h`, `2h` or `3h`".
fn one_of(names: &[impl Display]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    let (last, others) = names.split_last().expect("a name");
    format!("{} or {last}", others.join(", "))
}

/// The example with its first `from` replaced by `to`.
#[track_caller]
fn example_with(from: &str, to: &str) -> String {
    with(EXAMPLE, &[(from, to)])
}

/// A declaration of `size` bytes: the example, then empty lines.
fn sized(size: usize) -> String {
    format!("{EXAMPLE}{}", "\n".repeat(size - EXAMPLE.len()))
}

/// Asserts that the reader refuses `marked`, read without its `^`, at the line and column where
/// the `^` stands, saying `message`.
#[track_caller]
fn refused(marked: &str, message: &str) {
    let (before, after) = marked.split_once('^').expect("a mark");
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or_default();
    let column = column.chars().count() + 1;
    let text = format!("{before}{after}");
    let error = read_declaration(text.as_bytes()).expect_err(&text);
    let expected = format!("spec/berth.yaml:{line}:{column}: {message}");
    assert_eq!(error.to_string(), expected, "{text}");
}
