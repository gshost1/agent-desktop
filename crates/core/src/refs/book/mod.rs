//! The session's ref book: `eN` numbers given to engine nodes at first print, the caller's cursor per app,
//! the current app and the pinned notes. `SessionState` is the seam between the commands that use it and the
//! store that keeps it; `MemorySessionState` keeps it for one process.

pub(crate) mod deskref_root;
pub(crate) mod disk;
pub(crate) mod memory_session_state;
pub(crate) mod ref_number;
pub(crate) mod ref_owner;
pub(crate) mod session_error;
pub(crate) mod session_state;

/// At most this many notes are kept; a new one evicts the oldest.
pub const MAX_NOTES: usize = 5;
/// A note longer than this many characters is refused with `note_too_long`.
pub const MAX_NOTE_CHARS: usize = 80;
