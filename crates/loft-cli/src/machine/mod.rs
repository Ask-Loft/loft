//! `loft` on the machine it runs on: the environment and configuration it reads, its version,
//! the network client, how it was installed, the update check, telemetry and the switches of both.

pub mod endpoints;
pub mod environment;
pub mod install;
pub mod launcher;
pub mod network;
pub mod record_install;
pub mod settings;
pub mod switch_command;
pub mod switches;
pub mod telemetry;
pub mod update_check;
pub mod version;
pub mod yard_connection;
