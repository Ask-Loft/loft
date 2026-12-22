//! Yard: its commands, the agents that write it, its format, the Claude Code, Codex
//! and Grok Build adapters, the page server and its views.

mod agents;
mod assembly;
mod base;
mod claude;
mod codex;
mod commands;
mod connected;
#[cfg(unix)]
mod dogfood;
mod format;
mod grok_build;
mod outside_runs;
mod page;
mod serve;
mod views;
