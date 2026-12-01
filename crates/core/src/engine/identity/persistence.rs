use super::node_table::NodeTable;
use crate::{AdapterError, StateFile};
use std::path::Path;

pub(crate) const MAX_TABLE_BYTES: u64 = 8 * 1024 * 1024;

/// Reads the table at `path`. A missing file is `None`; a file that is too large or does not parse is an
/// error, never a silent fresh table.
pub(crate) fn load(path: &Path) -> Result<Option<NodeTable>, AdapterError> {
    let Some(bytes) = StateFile::at(path.to_path_buf()).read(MAX_TABLE_BYTES)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|error| {
        AdapterError::internal(format!("The node table at {} is corrupt", path.display()))
            .with_platform_detail(error.to_string())
    })
}

/// Writes the table to `path` privately and atomically, refusing any payload that exceeds `MAX_TABLE_BYTES`.
pub(crate) fn save(table: &NodeTable, path: &Path) -> Result<(), AdapterError> {
    let bytes = serde_json::to_vec(table).map_err(|error| {
        AdapterError::internal("Could not encode the node table")
            .with_platform_detail(error.to_string())
    })?;
    if bytes.len() as u64 > MAX_TABLE_BYTES {
        return Err(AdapterError::internal(format!(
            "The node table for {} exceeds the {} byte limit ({} bytes)",
            path.display(),
            MAX_TABLE_BYTES,
            bytes.len()
        )));
    }
    StateFile::at(path.to_path_buf()).write(&bytes)
}

#[cfg(test)]
#[path = "persistence_tests.rs"]
mod tests;
