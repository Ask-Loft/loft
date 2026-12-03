//! The release: its changelog, its check and workflow, and the npm packages it publishes.

mod changelog;
mod check;
#[cfg(unix)]
mod npm;
#[cfg(unix)]
mod npm_install;
mod workflow;
