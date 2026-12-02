pub(crate) mod act;
pub(crate) mod action_error;
pub(crate) mod check;
pub(crate) mod click;
pub mod context;
pub(crate) mod do_steps;
pub(crate) mod drag;
pub(crate) mod fill;
pub(crate) mod find;
pub(crate) mod focus;
pub(crate) mod hover;
pub(crate) mod kind_check;
pub(crate) mod model_target;
pub(crate) mod note;
pub(crate) mod open;
pub(crate) mod press;
pub mod qualifier;
pub(crate) mod read;
pub(crate) mod scroll;
pub mod scroll_direction;
pub(crate) mod select;
pub(crate) mod snap;
pub mod snap_options;
pub mod step;
pub(crate) mod target;
pub mod target_spec;
pub(crate) mod type_text;
pub(crate) mod uncheck;
pub mod verb;
pub(crate) mod view;
pub(crate) mod wait;
pub mod wait_spec;
pub(crate) mod window;

#[cfg(test)]
#[path = "operation_tests.rs"]
mod operation_tests;
#[cfg(test)]
#[path = "session_tests.rs"]
mod session_tests;
#[cfg(test)]
#[path = "target_tests.rs"]
mod target_tests;
#[cfg(test)]
mod test_support;
