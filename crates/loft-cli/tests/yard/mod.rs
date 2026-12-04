//! Yard: its commands, the agents that write it, its format, the Claude Code and Codex
//! adapters, the page server and its views.

mod agents;
mod assembly;
mod base;
mod claude;
mod codex;
mod commands;
#[cfg(unix)]
mod dogfood;
mod event_ids;
mod format;
mod home;
mod outside_runs;
mod page;
mod serve;
mod station_briefs;
mod views;
