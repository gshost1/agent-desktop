use crate::storage::state_file::StateFile;
use crate::{AdapterError, AppId, EngineError};
use std::path::{Path, PathBuf};

pub(super) fn configured() -> Result<PathBuf, EngineError> {
    std::env::var_os("DESKREF_HOME")
        .map(PathBuf::from)
        .or_else(|| crate::refs::home_dir().map(|home| home.join(".deskref")))
        .ok_or_else(|| {
            AdapterError::internal("No home directory; set DESKREF_HOME to a storage root").into()
        })
}

pub(super) fn legacy_directory(root: &Path) -> PathBuf {
    root.join("engine").join("legacy")
}

pub(super) fn app_file(directory: &Path, app: &AppId) -> StateFile {
    StateFile::at(
        directory
            .join(format!("{}-{}", app.pid, app.started_ms))
            .join("state.json"),
    )
}
