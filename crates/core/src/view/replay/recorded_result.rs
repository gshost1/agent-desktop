use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::recorded_error::RecordedError;

/// What one recorded call returned: the method's value as JSON, or its error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum RecordedResult {
    Ok { value: Value },
    Err { error: RecordedError },
}
