//! The agents that write Yard Log: who calls, what each host covers, consultation, continued
//! sessions, delegation, plans, the skill and the worktrees they work in.

mod callers;
pub(crate) mod capabilities;
mod consultation;
mod continuation;
mod continued_holds;
mod delegation;
mod hosts;
mod live_sessions;
mod plan_approval;
mod preapproval;
mod skill;
mod stay_out;
mod working_tree;
