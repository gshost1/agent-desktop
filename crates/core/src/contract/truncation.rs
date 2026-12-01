use serde::{Deserialize, Serialize};

/// What the engine's own read budget left unread. Print budgets belong to the surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truncation {
    pub nodes_read: u32,
    pub reason: String,
}
