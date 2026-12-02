use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{CursorEntry, MAX_NOTE_CHARS, MAX_NOTES, MAX_OWNERS, storage_error};
use crate::contract::app_id::AppId;
use crate::contract::node_id::NodeId;
use crate::refs::book::ref_number::RefNumber;
use crate::refs::book::ref_owner::RefOwner;
use crate::refs::book::session_error::SessionError;

const FORMAT_VERSION: u64 = 4;

#[derive(Serialize, Deserialize)]
pub(super) struct SessionData {
    format_version: u64,
    pub(super) last_number: u64,
    pub(super) owners: VecDeque<(RefNumber, RefOwner)>,
    /// `(pid, started_ms, cursor, model)`, oldest write first.
    pub(super) cursors: VecDeque<CursorEntry>,
    pub(super) current_app: Option<AppId>,
    pub(super) notes: VecDeque<String>,
    #[serde(default)]
    pub(super) identities: BTreeMap<RefNumber, String>,
}

impl Default for SessionData {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            last_number: 0,
            owners: VecDeque::new(),
            cursors: VecDeque::new(),
            current_app: None,
            notes: VecDeque::new(),
            identities: BTreeMap::new(),
        }
    }
}

impl SessionData {
    pub(super) fn parse(bytes: &[u8], path: &Path) -> Result<Self, SessionError> {
        let value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|error| storage_error("decode", path, error))?;
        let version = value
            .get("format_version")
            .and_then(serde_json::Value::as_u64);
        if !matches!(version, Some(2 | 3 | FORMAT_VERSION)) {
            let found = version.map_or_else(|| "none".to_string(), |v| v.to_string());
            return Err(storage_error(
                "read",
                path,
                format!("unsupported format version {found}"),
            ));
        }
        let mut data: Self =
            serde_json::from_value(value).map_err(|error| storage_error("decode", path, error))?;
        data.format_version = FORMAT_VERSION;
        if data.notes.len() > MAX_NOTES
            || data
                .notes
                .iter()
                .any(|note| note.chars().count() > MAX_NOTE_CHARS)
        {
            return Err(storage_error("read", path, "invalid pinned notes"));
        }
        Ok(data)
    }

    pub(super) fn index_owners(
        &self,
        path: &Path,
    ) -> Result<BTreeMap<(i32, u64, NodeId), RefNumber>, SessionError> {
        let mut numbers = BTreeMap::new();
        let mut last = RefNumber(0);
        if self.owners.len() > MAX_OWNERS {
            return Err(storage_error("read", path, "too many ref owners"));
        }
        for (number, owner) in &self.owners {
            if *number <= last
                || number.0 > self.last_number
                || numbers
                    .insert((owner.app.pid, owner.app.started_ms, owner.id), *number)
                    .is_some()
            {
                return Err(storage_error("read", path, "invalid ref owner map"));
            }
            last = *number;
        }
        Ok(numbers)
    }
}
