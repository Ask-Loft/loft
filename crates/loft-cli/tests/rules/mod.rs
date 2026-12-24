//! The rules every command follows by its tags: reading and writing the tree, needing a
//! repository, its output closed early, its JSON schema, and the branch a yard command names.

mod closed_output;
mod needs_repository;
mod reads_tree;
mod schemas;
mod writes_tree;
mod yard_branch;
