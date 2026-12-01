use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::contract::engine_error::EngineError;

/// What one recorded call returned: the method's value as JSON, its error, or why the value could not be recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum RecordedResult {
    Ok { value: Value },
    Err { error: EngineError },
    Unrecordable { reason: String },
}
