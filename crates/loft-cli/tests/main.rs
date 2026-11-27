//! The integration tests of the `loft` command line, as one binary: a module for each file beside
//! this one, and the modules they share. One binary is linked once, and checked once by the
//! operating system before its first run.

#[path = "common/base.rs"]
mod base;
mod browser_contract;
#[path = "common/commands.rs"]
mod commands;
mod common;
mod conformance;
#[path = "common/help.rs"]
mod help;
#[path = "common/markdown.rs"]
mod markdown;
#[path = "common/repo.rs"]
mod repo;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/served.rs"]
mod served;
#[path = "common/snapshot.rs"]
mod snapshot;
#[path = "common/workflow.rs"]
mod workflow;
#[path = "common/yard.rs"]
mod yard;

mod american_english;
mod check;
mod check_baseline;
mod checks_for_updates;
mod citations;
mod clock_port;
mod closed_output;
mod collector_contract;
mod find;
mod fmt;
mod import;
mod import_openspec;
mod init;
mod merge_contract;
mod merge_driver;
mod merge_driver_install;
mod needs_repository;
mod network_client;
#[cfg(unix)]
mod npm;
#[cfg(unix)]
mod npm_install;
mod plugin_hooks;
mod plugin_settings;
mod plugins;
mod publish;
mod publish_connected;
mod publish_connected_reach;
mod publish_former;
mod publish_meet_contract;
mod publish_settle;
mod pull;
mod pull_checks;
mod reads_tree;
mod reconcile;
mod reconcile_located;
mod record_install;
mod release_check;
mod release_feed_contract;
mod release_workflow;
mod remote_connect;
mod remote_connect_refusals;
mod remote_contract;
mod remote_contract_auth;
mod remote_contract_failures;
mod remote_contract_origins;
mod remote_contract_refreshes;
mod remote_contract_refusals;
mod remote_contract_resources;
mod remote_contract_skill;
mod remote_contract_token_requests;
mod remote_contract_writes;
mod remote_login;
mod remote_reach;
mod remote_refresh;
mod remote_remove;
mod remote_set_help;
mod remote_sign_in_refusals;
mod render;
mod render_openspec;
mod review;
mod schemas;
mod sends_telemetry;
mod setup_report;
mod shipped_binary;
mod skill;
mod skill_files;
mod skill_format;
mod skill_hosts;
mod skill_install;
#[cfg(unix)]
mod skill_package;
mod skill_server;
mod source_limits;
mod status;
mod status_decisions;
mod telemetry_event;
mod telemetry_failures;
mod telemetry_notice;
mod telemetry_order;
mod telemetry_switches;
mod telemetry_tokens;
mod terms;
mod test_locator;
mod test_modules;
mod update_check;
mod update_check_switches;
mod verify;
mod version;
mod writes_skill;
mod writes_skill_settings;
mod writes_tree;
mod yard_answer;
mod yard_base;
mod yard_callers;
mod yard_capabilities;
mod yard_claude_events;
mod yard_claude_guards;
mod yard_claude_hook;
mod yard_claude_spec_state;
mod yard_close;
mod yard_codex;
mod yard_codex_cachewrite;
mod yard_codex_consult;
mod yard_codex_contract;
mod yard_codex_delegation;
mod yard_codex_guards;
mod yard_codex_notifications;
mod yard_codex_outbox;
mod yard_codex_skill;
mod yard_codex_spec_state;
mod yard_codex_tasks;
mod yard_codex_usage;
mod yard_codex_watch;
mod yard_commands;
mod yard_consultation;
mod yard_continue;
mod yard_continued_holds;
mod yard_delegation;
#[cfg(unix)]
mod yard_dogfood;
mod yard_event_ids;
mod yard_home;
mod yard_hosts;
mod yard_live_sessions;
mod yard_merge_contract;
mod yard_merge_driver;
mod yard_newer;
mod yard_page;
mod yard_page_browser;
mod yard_plan_approval;
mod yard_preapproval;
mod yard_protocol;
mod yard_published;
mod yard_read;
mod yard_read_context;
mod yard_read_history;
mod yard_serve;
mod yard_serve_access;
mod yard_serve_base;
mod yard_serve_consult;
mod yard_serve_delegation;
mod yard_serve_events;
mod yard_serve_inherited;
mod yard_serve_logs;
mod yard_serve_modes;
mod yard_serve_networks;
mod yard_serve_page_data;
mod yard_serve_spelling;
mod yard_serve_subagents;
mod yard_serve_trees;
mod yard_serve_usage;
mod yard_serve_working_tree;
mod yard_settle;
mod yard_skill;
mod yard_take_up;
mod yard_task;
mod yard_upgrade;
mod yard_upgrade_events;
mod yard_upgrade_totals;
mod yard_view_constraints;
mod yard_view_placement;
mod yard_view_reports;
mod yard_view_sections;
mod yard_view_subjects;
mod yard_views;
mod yard_wait;
mod yard_working_tree;
mod yard_write;
mod yard_write_mode_events;
