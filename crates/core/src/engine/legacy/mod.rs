//! LegacyEngine: the Engine contract on top of PlatformAdapter, snapshots and the ref-action pipeline.
#![allow(dead_code)]

pub(crate) mod act;
pub(crate) mod action_for;
pub(crate) mod app_state;
pub(crate) mod delivery_for;
pub(crate) mod engine_impl;
#[cfg(test)]
pub(crate) mod fake_adapter;
pub(crate) mod legacy_engine;
pub(crate) mod lifecycle;
pub(crate) mod locate;
pub(crate) mod merge_refs;
pub(crate) mod model_walk;
pub(crate) mod query;
pub(crate) mod read_window;
pub(crate) mod ref_binding;
pub(crate) mod screenshot;
pub(crate) mod wait;
pub(crate) mod window_binding;
pub(crate) mod window_ids;
pub(crate) mod window_inventory;
