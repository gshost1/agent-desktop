//! Types and the `Engine` trait shared by the engine and the surface (spec/engine-contract-2.0.md).
//! Every type is serde, because it crosses the resident-process socket and replay tests feed recorded JSON.

pub(crate) mod action_outcome;
pub(crate) mod anchor;
pub(crate) mod app_id;
pub(crate) mod app_model;
pub(crate) mod block;
pub(crate) mod block_kind;
pub(crate) mod change;
pub(crate) mod change_set;
pub(crate) mod changes_since;
pub(crate) mod control;
pub(crate) mod control_state;
pub(crate) mod delivery;
pub(crate) mod engine;
pub(crate) mod engine_action;
pub(crate) mod engine_error;
pub(crate) mod engine_locator;
pub(crate) mod item;
pub(crate) mod node_id;
pub(crate) mod observation;
pub(crate) mod pointer_button;
pub(crate) mod read_out;
pub(crate) mod readback;
pub(crate) mod refusal_code;
pub(crate) mod role_word;
pub(crate) mod scroll_to;
pub(crate) mod search_hit;
pub(crate) mod search_out;
pub(crate) mod settle;
pub(crate) mod stable_key;
pub(crate) mod target;
pub(crate) mod text_item;
pub(crate) mod truncation;
pub(crate) mod wait_condition;
pub(crate) mod wait_outcome;
pub(crate) mod window_kind;
pub(crate) mod window_model;
pub(crate) mod window_summary;

/// Bumped with every change to spec/engine-contract-2.0.md that changes these types.
pub const CONTRACT_VERSION: u32 = 19;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
