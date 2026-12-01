use serde::{Deserialize, Serialize};

/// What identifies one element to the engine across reads: its remote token when the platform has one, else
/// a structural path of roles and names from the window. Both are scoped to the process that serves the element.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKey {
    Token { pid: i32, token: String },
    Path { pid: i32, path: String },
}

impl NodeKey {
    pub fn pid(&self) -> i32 {
        match self {
            NodeKey::Token { pid, .. } | NodeKey::Path { pid, .. } => *pid,
        }
    }
}

#[cfg(test)]
#[path = "node_key_tests.rs"]
mod tests;
