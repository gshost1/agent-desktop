use super::refusal_code::RefusalCode;
use crate::AdapterError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A refusal or failure that crosses the socket and replays from JSON, unlike `AdapterError`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineError {
    pub code: RefusalCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl EngineError {
    pub fn not_supported(method: &str) -> Self {
        Self {
            code: RefusalCode::PlatformNotSupported,
            message: format!("{method} is not supported on this platform"),
            details: None,
        }
    }
}

impl From<AdapterError> for EngineError {
    fn from(error: AdapterError) -> Self {
        Self {
            code: RefusalCode::from(&error.code),
            message: error.message,
            details: error.details,
        }
    }
}
