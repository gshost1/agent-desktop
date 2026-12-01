use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

/// A scope or ordering anchor: an element by ref, or by text the engine resolves with its anchor ranking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Anchor {
    Id { id: NodeId },
    Text { text: String },
}
