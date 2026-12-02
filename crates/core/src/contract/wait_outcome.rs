use super::change_set::ChangeSet;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitOutcome {
    pub met: bool,
    pub version: u64,
    pub elapsed_ms: u64,
    /// The net change from the model version the wait started at to `version`.
    pub changes: ChangeSet,
}
