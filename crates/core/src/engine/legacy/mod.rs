//! LegacyEngine: the Engine contract on top of PlatformAdapter, snapshots and the ref-action pipeline.

pub(crate) mod act;
mod act_readback;
mod act_scroll;
mod act_target;
pub(crate) mod action_for;
mod action_settle;
mod app_locks;
pub(crate) mod app_state;
pub(crate) mod closest;
mod degraded_inventory;
pub(crate) mod delivery_for;
pub(crate) mod engine_impl;
#[cfg(test)]
mod fake_action_effects;
#[cfg(test)]
pub(crate) mod fake_action_seams;
#[cfg(test)]
pub(crate) mod fake_adapter;
#[cfg(test)]
mod fake_ax_inventory;
#[cfg(test)]
mod fake_live;
#[cfg(test)]
mod fake_menubar_read;
#[cfg(test)]
mod fake_read_effects;
#[cfg(test)]
mod fake_renderer;
#[cfg(test)]
mod fake_strict;
#[cfg(test)]
mod fake_system;
mod inventory_model;
pub(crate) mod legacy_engine;
#[cfg(test)]
pub(crate) mod legacy_home;
pub(crate) mod lifecycle;
pub(crate) mod live_app;
pub(crate) mod locate;
mod locate_read;
pub(crate) mod locate_scope;
pub(crate) mod locator_description;
pub(crate) mod menu_path_error;
pub(crate) mod merge_refs;
pub(crate) mod model_walk;
pub(crate) mod name_match;
mod option_match;
mod press;
pub(crate) mod query;
mod read_menubar;
mod read_reconcile;
mod read_retry;
mod read_snapshots;
pub(crate) mod read_window;
mod read_window_refresh;
pub(crate) mod ref_binding;
mod renderer_cache;
pub(crate) mod screenshot;
pub(crate) mod scroll_target;
mod state_lock;
mod state_prune;
mod state_root;
pub(crate) mod wait;
pub(crate) mod window_binding;
pub(crate) mod window_ids;
pub(crate) mod window_inventory;
mod window_read;
