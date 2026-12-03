mod adapter;
pub(crate) mod app;
pub(crate) mod appkit_bridge;
pub(crate) mod cocoa_runtime;
pub(crate) mod connection_warmup;
pub(crate) mod cursor_overlay;
pub(crate) mod display;
pub(crate) mod display_work_area;
pub(crate) mod focus;
pub(crate) mod focus_bridge;
pub(crate) mod focus_bridge_result;
pub(crate) mod focus_retry;
pub(crate) mod inventory_recapture;
pub(crate) mod key_dispatch;
pub(crate) mod launch;
pub(crate) mod launch_callback_result;
pub(crate) mod launch_completion;
pub(crate) mod launch_plan;
pub(crate) mod launch_target;
pub(crate) mod launch_workspace;
pub(crate) mod menu_shortcut;
pub(crate) mod permissions;
pub(crate) mod process;
pub(crate) mod ref_focus_window;
pub(crate) mod renderer_activation;
pub(crate) mod renderer_kind;
pub(crate) mod screenshot;
pub(crate) mod signals;
pub(crate) mod wait;
pub(crate) mod window;

#[cfg(test)]
#[path = "screen_bridge_contract_tests.rs"]
mod screen_bridge_contract_tests;
