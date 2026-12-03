use super::ScanMatch;

/// The conservative locator evidence one scanned row carries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowAssessment {
    pub target_matches: Vec<ScanMatch>,
    pub scope_matches: Vec<ScanMatch>,
    pub complete: bool,
}

impl RowAssessment {
    pub(crate) fn incomplete() -> Self {
        Self {
            target_matches: Vec::new(),
            scope_matches: Vec::new(),
            complete: false,
        }
    }

    pub(crate) fn complete() -> Self {
        Self {
            target_matches: Vec::new(),
            scope_matches: Vec::new(),
            complete: true,
        }
    }
}
