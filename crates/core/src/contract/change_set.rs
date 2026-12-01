use super::change::Change;
use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

/// Changes from version `from` to `to`; `overflow` means more records than the cap, so the surface prints the full view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSet {
    pub from: u64,
    pub to: u64,
    pub records: Vec<Change>,
    /// Ids that changed in at least 2 of the last 8 versions: background churn the surface folds into one line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub churn: Vec<NodeId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overflow: bool,
}
