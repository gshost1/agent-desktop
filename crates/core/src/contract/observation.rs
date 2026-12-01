use super::app_model::AppModel;
use super::changes_since::ChangesSince;
use serde::{Deserialize, Serialize};

/// A model and the changes that led to it, read at the same version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub model: AppModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<ChangesSince>,
}
