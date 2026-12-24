//! Where the branch stands in git, as a write of its Yard Log keeps it in `git.yaml`: what git
//! answers, and what the store saves; and Yard Log's passport, which a write in connected mode
//! sends beside the position.

mod git;
pub mod passport;
pub mod saved;
mod sent;
