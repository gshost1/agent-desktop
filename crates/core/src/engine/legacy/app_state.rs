use super::{ref_binding::RefBinding, window_binding::WindowBinding};
use crate::engine::{identity::node_table::NodeTable, model::model_history::ModelHistory};
use crate::storage::state_file::StateFile;
use crate::{AdapterError, AppInfo, EngineError, NodeId, RefEntry};
use serde::{Deserialize, Serialize};

const MAX_STATE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct LegacyAppState {
    pub(crate) table: NodeTable,
    pub(crate) history: ModelHistory,
    pub(crate) refs: Vec<RefBinding>,
    pub(crate) windows: Vec<WindowBinding>,
}

impl LegacyAppState {
    pub(crate) fn file(app: &AppInfo) -> Result<StateFile, EngineError> {
        let instance = app.process_instance.as_deref().filter(|id| !id.is_empty());
        let process = format!("{}-{}", app.pid, instance.unwrap_or("none"));
        Ok(StateFile::under_state_root(&[
            "engine",
            "legacy",
            &process,
            "state.json",
        ])?)
    }

    pub(crate) fn load(file: &StateFile) -> Result<Self, EngineError> {
        match file.read(MAX_STATE_BYTES)? {
            Some(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
                AdapterError::internal(format!("Invalid legacy engine state: {error}")).into()
            }),
            None => Ok(Self {
                table: NodeTable::new_salted(),
                history: ModelHistory::new(),
                refs: Vec::new(),
                windows: Vec::new(),
            }),
        }
    }

    pub(crate) fn save(&self, file: &StateFile) -> Result<(), EngineError> {
        let bytes = serde_json::to_vec(self).map_err(|error| {
            AdapterError::internal(format!("Could not encode legacy engine state: {error}"))
        })?;
        if bytes.len() as u64 > MAX_STATE_BYTES {
            return Err(AdapterError::internal("Legacy engine state exceeds 16 MiB").into());
        }
        Ok(file.write(&bytes)?)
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
