use std::fmt;

/// Why a record could not be applied: the index of the offending record and what did not match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApplyError {
    pub index: usize,
    pub message: String,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "record {}: {}", self.index, self.message)
    }
}

impl std::error::Error for ApplyError {}
