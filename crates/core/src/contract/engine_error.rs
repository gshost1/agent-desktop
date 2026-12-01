use super::node_id::NodeId;
use super::refusal_code::RefusalCode;
use crate::AdapterError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A refusal or failure that crosses the socket and replays from JSON, unlike `AdapterError`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineError {
    pub code: RefusalCode,
    pub message: String,
    /// The matches of an `ambiguous_target` refusal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<NodeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl EngineError {
    pub fn not_supported(method: &str) -> Self {
        Self {
            code: RefusalCode::PlatformNotSupported,
            message: format!("{method} is not supported on this platform"),
            candidates: Vec::new(),
            details: None,
        }
    }
}

impl From<AdapterError> for EngineError {
    fn from(error: AdapterError) -> Self {
        Self {
            code: RefusalCode::from(&error.code),
            message: error.message,
            candidates: Vec::new(),
            details: error.details,
        }
    }
}
