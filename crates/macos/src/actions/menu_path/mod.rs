//! Presses a menu item named by its titles from the menu bar. Every segment is resolved against the live menu
//! before anything is pressed; a menu whose items are built only when it opens is opened to read it and closed
//! again when the path turns out not to resolve.

pub(crate) mod menu_level;
pub(crate) mod menu_open_gate;
pub(crate) mod menu_open_state;
pub(crate) mod menu_open_wait;
pub(crate) mod menu_path_errors;
pub(crate) mod menu_path_press;
pub(crate) mod menu_path_walk;
pub(crate) mod menu_segment_walk;
