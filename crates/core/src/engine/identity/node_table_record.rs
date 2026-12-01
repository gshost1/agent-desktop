use super::node_table_entry::NodeTableEntry;
use crate::NodeId;
use serde::{Deserialize, Serialize};

/// The stored form of a `NodeTable`: its keys as a list, because a `NodeKey` cannot be a JSON object key.
/// For each id the first listed key is its primary key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct NodeTableRecord {
    pub(crate) salt: u32,
    pub(crate) next: u64,
    pub(crate) entries: Vec<NodeTableEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) stale_reads: Vec<(NodeId, u32)>,
}
