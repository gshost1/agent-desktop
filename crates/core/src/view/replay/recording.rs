use serde::{Deserialize, Serialize};

use super::recorded_call::RecordedCall;
use super::replay_failure;
use crate::contract::CONTRACT_VERSION;
use crate::contract::engine_error::EngineError;

/// An ordered list of engine calls and their results, stamped with the contract version that produced it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub contract_version: u32,
    pub calls: Vec<RecordedCall>,
}

impl Recording {
    pub fn new(calls: Vec<RecordedCall>) -> Self {
        Self {
            contract_version: CONTRACT_VERSION,
            calls,
        }
    }

    /// Parses a recording and refuses one made under another contract version, whose types may differ.
    pub fn from_json(text: &str) -> Result<Self, EngineError> {
        let recording: Self = serde_json::from_str(text)
            .map_err(|err| replay_failure(format!("recording is not valid JSON: {err}")))?;
        if recording.contract_version != CONTRACT_VERSION {
            return Err(replay_failure(format!(
                "recording was made under contract {}, this build speaks contract {CONTRACT_VERSION}",
                recording.contract_version
            )));
        }
        Ok(recording)
    }

    pub fn to_json(&self) -> Result<String, EngineError> {
        serde_json::to_string_pretty(self)
            .map_err(|err| replay_failure(format!("recording did not serialize: {err}")))
    }
}
