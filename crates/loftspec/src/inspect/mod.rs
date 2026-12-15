//! Reading a document for what is wrong with it or what it lacks: the linter, the check that runs
//! the validator and the linter over a tree, the trace links to tests, and the queries that find
//! an element by its key, slug or label.

pub mod check;
pub mod lint;
pub mod query;
pub mod trace;
