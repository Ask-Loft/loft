//! The rules every command follows by its tags: reading and writing the tree, needing a
//! repository, its output closed early, and its JSON schema.

mod closed_output;
mod needs_repository;
pub(crate) mod reads_tree;
mod schemas;
mod writes_tree;
