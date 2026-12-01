use std::fmt;

use serde::{Deserialize, Serialize};

/// A printed ref, `e` and a decimal number. Numbers start at 1 and only grow within a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RefNumber(pub u64);

impl RefNumber {
    /// Reads `e12`; anything else, `e0` and padded forms such as `e012` included, is not a ref.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('e')?;
        if digits.is_empty()
            || digits.starts_with('0')
            || !digits.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        digits.parse().ok().map(Self)
    }
}

impl fmt::Display for RefNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e{}", self.0)
    }
}

#[cfg(test)]
#[path = "ref_number_tests.rs"]
mod tests;
