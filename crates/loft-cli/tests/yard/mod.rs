//! Yard: its commands, the agents that write it, its format, the Claude Code, Codex
//! and Grok Build adapters, the page server and its views.

mod agents;
mod base;
mod claude;
mod codex;
mod commands;
#[cfg(unix)]
mod dogfood;
mod event_ids;
mod format;
mod grok_build;
mod home;
mod outside_runs;
mod page;
mod serve;
mod views;
