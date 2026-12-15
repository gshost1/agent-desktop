mod adapter;
pub(crate) mod blocked_combo;
pub(crate) mod clipboard;
pub(crate) mod event_tag;
#[cfg(all(test, feature = "interactive-tests"))]
mod interactive_test;
pub(crate) mod keyboard;
pub(crate) mod mouse;
pub(crate) mod pointer_report;
