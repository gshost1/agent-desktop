use std::fmt;

/// Why the session state refused a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// The note is longer than `MAX_NOTE_CHARS`; printed as the surface code `note_too_long`.
    NoteTooLong { max: usize },
    /// The store could not be read or written.
    Storage { message: String },
    /// Another command of the same session held its lock until this command's deadline.
    Busy { lock: String },
    /// The session id is not 1-64 characters from `[a-z0-9_-]`, or is a reserved device name.
    InvalidId { id: String },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoteTooLong { max } => write!(f, "a note holds at most {max} characters"),
            Self::Storage { message } => write!(f, "session state: {message}"),
            Self::Busy { lock } => write!(f, "another command of this session holds {lock}"),
            Self::InvalidId { id } => write!(
                f,
                "invalid session id {id:?}: use 1-64 characters from [a-z0-9_-], not a reserved device name"
            ),
        }
    }
}

impl std::error::Error for SessionError {}
