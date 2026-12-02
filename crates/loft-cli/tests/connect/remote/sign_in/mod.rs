//! Signing in to a remote: logging in, refreshing, the refusals and stalls of a sign-in, its
//! companions, and the browser it opens.

mod browser_contract;
pub(crate) mod companions;
mod login;
mod login_public;
mod refresh;
pub(crate) mod refusals;
mod stalls;
