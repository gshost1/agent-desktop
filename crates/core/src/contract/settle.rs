use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Settle {
    Quiet {
        ms: u64,
    },
    /// The engine's own settle cap ended the wait for quiet.
    Capped {
        ms: u64,
    },
    /// The caller's deadline ended the wait for quiet before the engine's cap.
    Deadline {
        ms: u64,
    },
}
