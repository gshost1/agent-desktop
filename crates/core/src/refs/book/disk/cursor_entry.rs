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

    pub(super) fn set_cursor(&mut self, version: u64) {
        let (pid, started, model) = match self {
            Self::Version3((pid, started, _)) => (*pid, *started, None),
            Self::Version4(parts) => (parts.0, parts.1, parts.3.clone()),
        };
        *self = Self::Version4(Box::new((pid, started, Some(version), model)));
    }

    pub(super) fn remember_model(&mut self, model: &AppModel) {
        let (pid, started, cursor) = match self {
            Self::Version3((pid, started, version)) => (*pid, *started, Some(*version)),
            Self::Version4(parts) => (parts.0, parts.1, parts.2),
        };
        *self = Self::Version4(Box::new((pid, started, cursor, Some(model.clone()))));
    }

    pub(super) fn model(&self, version: u64) -> Option<&AppModel> {
        match self {
            Self::Version3(_) => None,
            Self::Version4(parts) => parts.3.as_ref().filter(|model| model.version == version),
        }
    }
}
