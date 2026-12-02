//! `loft remote`: connecting a document, the addresses and answers it accepts, reaching the
//! remote and its companions, and removing it.

mod address_characters;
mod address_checks;
mod answer_limits;
mod companion_escapes;
pub(crate) mod connect;
mod connect_notice;
mod connect_refusals;
mod contract;
mod escapes;
mod reach;
mod reach_companions;
mod remove;
mod set_help;
mod sign_in;
