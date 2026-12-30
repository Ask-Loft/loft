//! What git tells of how a Yard Log reached a branch and whose commits came with it: the commit
//! that brought it in, the commit that merged the branch it is the Yard Log of, which a branch cut
//! from that one may have come before and which may have been rewritten since, and whether a branch
//! took over the commits of that one unchanged, as a fast-forward does.

mod calls;
mod own;
mod took_over;

pub use calls::{Arrival, BROUGHT, CHAIN, CHANGED, COMMON_COMMIT, PAST_TIPS, UNMATCHED};
pub use took_over::Heads;
