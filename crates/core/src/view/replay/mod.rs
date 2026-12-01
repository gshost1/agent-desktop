pub(crate) mod engine_call;
pub(crate) mod recorded_call;
pub(crate) mod recorded_result;
pub(crate) mod recording;
pub(crate) mod recording_engine;
pub(crate) mod replay_engine;

use crate::contract::engine_error::EngineError;
use crate::contract::refusal_code::RefusalCode;

/// The replay harness's own failures: a recording that does not fit, or a call that differs from it.
pub(crate) fn replay_failure(message: String) -> EngineError {
    EngineError {
        code: RefusalCode::Internal,
        message,
        details: None,
        candidates: vec![],
    }
}
