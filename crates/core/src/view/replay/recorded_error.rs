use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AdapterError, DeliverySemantics, ErrorCode};

/// An `AdapterError` as it crosses a recording: code, texts, details and delivery disposition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    #[serde(default)]
    pub disposition: DeliverySemantics,
}

impl From<&AdapterError> for RecordedError {
    fn from(error: &AdapterError) -> Self {
        Self {
            code: error.code.clone(),
            message: error.message.clone(),
            suggestion: error.suggestion.clone(),
            platform_detail: error.platform_detail.clone(),
            details: error.details.clone(),
            disposition: error.disposition,
        }
    }
}

impl From<RecordedError> for AdapterError {
    fn from(recorded: RecordedError) -> Self {
        let mut error = AdapterError::new(recorded.code, recorded.message)
            .with_disposition(recorded.disposition);
        if let Some(suggestion) = recorded.suggestion {
            error = error.with_suggestion(suggestion);
        }
        if let Some(detail) = recorded.platform_detail {
            error = error.with_platform_detail(detail);
        }
        if let Some(details) = recorded.details {
            error = error.with_details(details);
        }
        error
    }
}
