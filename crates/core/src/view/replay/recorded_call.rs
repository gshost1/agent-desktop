use serde::{Deserialize, Serialize};

use super::engine_call::EngineCall;
use super::recorded_result::RecordedResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedCall {
    pub call: EngineCall,
    #[serde(flatten)]
    pub result: RecordedResult,
}
