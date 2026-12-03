/// Terminal completeness of a deferred-row locator scan. `Complete` means
/// every unskipped row produced complete role, name and child evidence;
/// `AmbiguousEarlyExit` is complete as well, because the second tier-zero
/// match itself proves the refusal. Everything else fails closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeferredScanOutcome {
    #[default]
    NotRequested,
    Complete,
    Incomplete,
    AmbiguousEarlyExit,
}

impl DeferredScanOutcome {
    pub fn complete(self) -> bool {
        matches!(self, Self::Complete | Self::AmbiguousEarlyExit)
    }
}
