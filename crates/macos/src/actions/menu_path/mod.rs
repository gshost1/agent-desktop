//! Presses a menu item named by its titles from the menu bar. Every segment is resolved against the live menu
//! while that menu is open; a menu whose items are built only when it opens is pressed open to read it and
//! closed again when the path turns out not to resolve.

pub(crate) mod menu_close_deadline;
pub(crate) mod menu_delivery;
pub(crate) mod menu_final_press;
pub(crate) mod menu_level;
pub(crate) mod menu_level_hydration;
pub(crate) mod menu_open_gate;
pub(crate) mod menu_open_outcome;
pub(crate) mod menu_open_state;
pub(crate) mod menu_open_wait;
pub(crate) mod menu_path_errors;
pub(crate) mod menu_path_press;
pub(crate) mod menu_path_walk;
pub(crate) mod menu_segment_walk;
pub(crate) mod menu_segment_walk_outcome;
