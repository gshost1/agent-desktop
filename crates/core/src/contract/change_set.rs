use super::change::Change;
use serde::{Deserialize, Serialize};

/// Changes from version `from` to `to`; `overflow` means more records than the cap, so the surface prints the full view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSet {
    pub from: u64,
    pub to: u64,
    pub records: Vec<Change>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overflow: bool,
}
