use super::{
    locator_description::LocatorDescription, ref_binding::RefBinding, window_binding::WindowBinding,
};
use crate::engine::{identity::node_table::NodeTable, model::model_history::ModelHistory};
use crate::storage::state_file::StateFile;
use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use crate::{AdapterError, AppId, AppModel, EngineError, NodeId, RefEntry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_STATE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct LegacyAppState {
    pub(crate) table: NodeTable,
    pub(crate) history: ModelHistory,
    pub(crate) refs: Vec<RefBinding>,
    pub(crate) windows: Vec<WindowBinding>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) descriptions: BTreeMap<NodeId, LocatorDescription>,
}

impl LegacyAppState {
    pub(crate) fn file(app: &AppId) -> Result<StateFile, EngineError> {
        let process = format!("{}-{}", app.pid, app.started_ms);
        Ok(StateFile::under_state_root(&[
            "engine",
            "legacy",
            &process,
            "state.json",
        ])?)
    }

    pub(crate) fn load(file: &StateFile) -> Result<Self, EngineError> {
        let reason = match file.read(MAX_STATE_BYTES) {
            Ok(Some(bytes)) => match serde_json::from_slice(&bytes) {
                Ok(state) => return Ok(state),
                Err(error) => error.to_string(),
            },
            Ok(None) => return Ok(Self::fresh()),
            Err(error) if is_size_refusal(&error) => error.to_string(),
            Err(error) => return Err(error.into()),
        };
        tracing::warn!(state_file = %file.path().display(), %reason, "Resetting unreadable LegacyEngine state");
        let mut state = Self::fresh();
        state.save(file)?;
        Ok(state)
    }

    fn fresh() -> Self {
        Self {
            table: NodeTable::new_salted(),
            history: ModelHistory::new(),
            refs: Vec::new(),
            windows: Vec::new(),
            descriptions: BTreeMap::new(),
        }
    }

    pub(crate) fn save(&mut self, file: &StateFile) -> Result<(), EngineError> {
        for binding in &mut self.refs {
            let entry = &mut binding.entry;
            if has_state(&entry.capabilities.states, SECURE) {
                entry.identity.value = entry
                    .identity
                    .value
                    .as_deref()
                    .filter(|value| !value.trim().is_empty())
                    .map(|_| SECURE_VALUE_MASK.to_owned());
            }
        }
        let bytes = serde_json::to_vec(self).map_err(encoding_error)?;
        if bytes.len() as u64 <= MAX_STATE_BYTES {
            return Ok(file.write(&bytes)?);
        }
        let mut models: HistoryRecord =
            serde_json::from_value(serde_json::to_value(&self.history).map_err(encoding_error)?)
                .map_err(encoding_error)?;
        while models.models.len() > 1 {
            models.models.remove(0);
            let history =
                serde_json::from_value(serde_json::to_value(&models).map_err(encoding_error)?)
                    .map_err(encoding_error)?;
            let original = std::mem::replace(&mut self.history, history);
            let outcome = serde_json::to_vec(&self)
                .map_err(encoding_error)
                .and_then(|bytes| {
                    if bytes.len() as u64 <= MAX_STATE_BYTES {
                        file.write(&bytes)?;
                        return Ok(true);
                    }
                    Ok(false)
                });
            if matches!(outcome, Ok(true)) {
                return Ok(());
            }
            self.history = original;
            outcome?;
        }
        Err(AdapterError::internal("Legacy engine state exceeds 16 MiB").into())
    }

    pub(crate) fn entry(&self, id: NodeId) -> Option<&RefEntry> {
        self.refs
            .iter()
            .find(|binding| binding.id == id)
            .map(|binding| &binding.entry)
    }

    pub(crate) fn window_id(&self, id: NodeId) -> Option<&str> {
        self.windows
            .iter()
            .find(|binding| binding.id == id)
            .map(|binding| binding.window_id.as_str())
    }
}

#[derive(Serialize, Deserialize)]
struct HistoryRecord {
    models: Vec<AppModel>,
}

fn is_size_refusal(error: &AdapterError) -> bool {
    matches!(
        error.platform_detail.as_deref(),
        Some("file exceeds its read limit" | "file grew beyond its read limit")
    )
}

fn encoding_error(error: serde_json::Error) -> AdapterError {
    AdapterError::internal(format!("Could not encode legacy engine state: {error}"))
}

#[cfg(test)]
#[path = "app_state_tests.rs"]
mod tests;
