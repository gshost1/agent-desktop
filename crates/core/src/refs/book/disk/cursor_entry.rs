use serde::{Deserialize, Serialize};

use crate::contract::app_model::AppModel;

type Entry = (i32, u64, Option<u64>, Option<AppModel>);

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum CursorEntry {
    Version3((i32, u64, u64)),
    Version4(Box<Entry>),
}

impl CursorEntry {
    pub(super) fn new(pid: i32, started_ms: u64) -> Self {
        Self::Version4(Box::new((pid, started_ms, None, None)))
    }

    pub(super) fn matches(&self, pid: i32, started_ms: u64) -> bool {
        match self {
            Self::Version3((mine, started, _)) => *mine == pid && *started == started_ms,
            Self::Version4(parts) => parts.0 == pid && parts.1 == started_ms,
        }
    }

    pub(super) fn cursor(&self) -> Option<u64> {
        match self {
            Self::Version3((_, _, version)) => Some(*version),
            Self::Version4(parts) => parts.2,
        }
    }

    pub(super) fn record_view(&mut self, model: &AppModel) {
        let (pid, started) = match self {
            Self::Version3((pid, started, _)) => (*pid, *started),
            Self::Version4(parts) => (parts.0, parts.1),
        };
        *self = Self::Version4(Box::new((
            pid,
            started,
            Some(model.version),
            Some(model.clone()),
        )));
    }

    pub(super) fn model(&self, version: u64) -> Option<&AppModel> {
        match self {
            Self::Version3(_) => None,
            Self::Version4(parts) => parts.3.as_ref().filter(|model| model.version == version),
        }
    }

    pub(super) fn stored_model_len(&self) -> Result<Option<usize>, serde_json::Error> {
        match self {
            Self::Version3(_) => Ok(None),
            Self::Version4(parts) => parts
                .3
                .as_ref()
                .map(|model| serde_json::to_vec(model).map(|bytes| bytes.len()))
                .transpose(),
        }
    }

    pub(super) fn drop_model(&mut self) {
        if let Self::Version4(parts) = self {
            parts.3 = None;
        }
    }
}
