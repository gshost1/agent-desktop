//! The elided app model: projection from an accessibility tree, diff, apply and per-app history.
#![cfg_attr(not(test), allow(dead_code, unused_imports))]

pub(crate) mod applier;
pub(crate) mod applier_elements;
pub(crate) mod apply;
pub(crate) mod apply_error;
pub(crate) mod apply_tree;
pub(crate) mod block_kind_for;
pub(crate) mod check_order;
pub(crate) mod diff;
pub(crate) mod element_diff;
pub(crate) mod item_slot;
pub(crate) mod item_walk;
pub(crate) mod longest_increasing;
pub(crate) mod model_history;
pub(crate) mod model_index;
#[cfg(test)]
mod model_test_support;
pub(crate) mod node_text;
pub(crate) mod project;
pub(crate) mod project_request;
pub(crate) mod projection;
pub(crate) mod projector;
pub(crate) mod role_word;
pub(crate) mod secret_text;
pub(crate) mod window_order;
pub(crate) mod window_source;

pub(crate) use apply::{apply, check_net};
pub(crate) use apply_error::ApplyError;
pub(crate) use check_order::check_order;
pub(crate) use diff::diff;
pub(crate) use model_history::{ModelHistory, cap_records};
pub(crate) use project::project;
pub(crate) use project_request::ProjectRequest;
pub(crate) use projection::Projection;
pub(crate) use window_order::settle_window_order;
pub(crate) use window_source::WindowSource;
