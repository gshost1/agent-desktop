use std::fmt;

/// Why the session state refused a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// The note is longer than `MAX_NOTE_CHARS`; printed as the surface code `note_too_long`.
    NoteTooLong { max: usize },
    /// The store could not be read or written.
    Storage { message: String },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoteTooLong { max } => write!(f, "a note holds at most {max} characters"),
            Self::Storage { message } => write!(f, "session state: {message}"),
        }
    }
}

impl std::error::Error for SessionError {}
