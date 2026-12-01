use agent_desktop_core::{Deadline, DiskSessionState, SessionState, VerbError};

/// The caller's session, kept on disk under `DESKREF_HOME` (default `~/.deskref`) so refs, cursors, the current app
/// and notes carry from one command to the next. The session stays locked until the command ends.
pub(crate) fn open(
    id: Option<&str>,
    deadline: &Deadline,
) -> Result<Box<dyn SessionState>, VerbError> {
    Ok(Box::new(DiskSessionState::open_configured(id, *deadline)?))
}
