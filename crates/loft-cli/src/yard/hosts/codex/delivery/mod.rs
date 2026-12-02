//! The delivery of the person's decisions to Codex: the app server it reaches and the account it
//! runs under, the discovery of a session's open decisions, the hooks that note them and the
//! worker that delivers them.

pub mod account;
pub mod app_server;
pub mod notification_discovery;
pub mod notification_hooks;
pub mod notification_worker;
