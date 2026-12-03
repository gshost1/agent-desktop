use super::{
    locator_description::LocatorDescription, model_walk, ref_binding::RefBinding,
    renderer_cache::RendererCache, window_binding::WindowBinding,
};
use crate::engine::{
    identity::{node_table::NodeTable, read_scope::ReadScope},
    model::model_history::ModelHistory,
    node_key::NodeKey,
};
use crate::storage::state_file::StateFile;
use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use crate::{AdapterError, AppModel, EngineError, NodeId, RefEntry};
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
    #[serde(default)]
    pub(super) renderer: RendererCache,
    #[serde(default)]
    pub(super) observation_busy: bool,
    #[serde(skip)]
    pub(super) locator_scan_complete: bool,
    #[serde(skip)]
    pub(super) locator_scan_ambiguous: bool,
}

impl LegacyAppState {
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
            renderer: RendererCache::default(),
            observation_busy: false,
            locator_scan_complete: false,
            locator_scan_ambiguous: false,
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

    pub(super) fn window_for_node(&self, id: NodeId) -> Option<NodeId> {
        if self.window_id(id).is_some() {
            return Some(id);
        }
        self.history
            .latest()
            .and_then(|model| model_walk::window_of(model, id))
            .or_else(|| {
                let source = self
                    .entry(id)
                    .and_then(|entry| entry.source.source_window_id.as_deref());
                let path_key = self
                    .table
                    .key_of(id)
                    .filter(|key| matches!(key, NodeKey::Path { .. }));
                self.windows
                    .iter()
                    .find(|binding| match source {
                        Some(key) => binding.window_id == key,
                        None => path_key.is_some_and(|key| {
                            ReadScope::windows(key.pid(), vec![binding.window_id.clone()])
                                .matches(key)
                        }),
                    })
                    .map(|binding| binding.id)
            })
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
