use super::truncation::Truncation;
use serde::{Deserialize, Serialize};

/// The text a read found, and what the engine could not read, with the same meaning as on the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadOut {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<Truncation>,
}
