//! The release: its changelog, its check and workflow, and the archives and npm packages it
//! publishes.

#[cfg(unix)]
mod archives;
mod changelog;
mod check;
mod notice;
#[cfg(unix)]
mod npm;
#[cfg(unix)]
mod npm_install;
mod workflow;
