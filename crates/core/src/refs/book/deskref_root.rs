use std::path::PathBuf;

use super::session_error::SessionError;

/// The deskref state root: `DESKREF_HOME` when set, else `~/.deskref`. Sessions, the engine's own state and the
/// resident process all live under it, so one variable moves all of them.
pub fn deskref_root() -> Result<PathBuf, SessionError> {
    resolve_root(
        std::env::var_os("DESKREF_HOME").map(PathBuf::from),
        crate::refs::home_dir,
    )
}

pub(crate) fn resolve_root(
    configured: Option<PathBuf>,
    home: impl FnOnce() -> Option<PathBuf>,
) -> Result<PathBuf, SessionError> {
    if let Some(root) = configured {
        return Ok(root);
    }
    home()
        .map(|path| path.join(".deskref"))
        .ok_or_else(|| SessionError::Storage {
            message: "no home directory; set DESKREF_HOME to a session storage root".into(),
        })
}
