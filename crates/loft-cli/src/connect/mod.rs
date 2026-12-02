//! A connected document: the client of its remote, and the commands that name, sign in to, pull
//! from and publish to it.

pub mod interface;
pub mod publish;
pub mod publish_remote;
pub mod pull;
pub mod remote;
pub mod remote_command;
