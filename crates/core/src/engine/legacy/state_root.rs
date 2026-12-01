use crate::refs::book::deskref_root::deskref_root;
use crate::storage::state_file::StateFile;
use crate::{AdapterError, AppId, EngineError};
use std::path::{Path, PathBuf};

pub(super) fn configured() -> Result<PathBuf, EngineError> {
    deskref_root()
        .and_then(|root| {
            if root.as_os_str().is_empty() {
                crate::refs::home_dir().map(|home| home.join(".deskref"))
            } else {
                Some(root)
            }
        })
        .ok_or_else(|| AdapterError::internal("no home directory; set DESKREF_HOME").into())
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
