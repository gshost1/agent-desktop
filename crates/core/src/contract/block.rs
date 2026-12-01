use super::block_kind::BlockKind;
use super::item::Item;
use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: NodeId,
    pub kind: BlockKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    /// List or table rows the engine knows exist but did not read, for the view's rows-below marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows_below: Option<u32>,
}
