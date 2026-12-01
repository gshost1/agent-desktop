//! The surface's printing side. `replay` records and replays `Engine` calls as JSON, so view, receipt and delta
//! tests run with no app and agent-data-gen can re-render recorded sessions offline.

pub(crate) mod render;
pub(crate) mod replay;
