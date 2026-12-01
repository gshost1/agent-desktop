use serde::{Deserialize, Serialize};

/// A menu item named by the titles on the way to it from the menu bar, in the process that owns the menu bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuPathRequest {
    pub pid: crate::ProcessId,
    pub segments: Vec<String>,
}
