//! Where the branch stands in git, as a write of its Yard Log keeps it in `git.yaml`: what git
//! answers, and what the store saves; where it stands against its base as git last fetched it,
//! and the merge base an Assembly keeps with it; and Yard Log's passport, which a write in
//! connected mode sends beside the position.

mod behind;
mod git;
mod merge_base;
mod passport;
mod saved;
mod sent;
