/// Terminal completeness of a deferred-row locator scan. `Complete` means
/// chrome completed and every unskipped row either proved it could not match
/// or was selected and hydrated completely. Everything else fails closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeferredScanOutcome {
    #[default]
    NotRequested,
    Complete,
    Incomplete,
}

impl DeferredScanOutcome {
    pub fn complete(self) -> bool {
        matches!(self, Self::Complete)
    }
}
