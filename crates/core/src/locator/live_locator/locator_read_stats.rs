use serde::Serialize;

use super::{DeferredScanOutcome, LocatorReadCounts, LocatorReadHealth};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LocatorReadStats {
    #[serde(flatten)]
    pub counts: LocatorReadCounts,
    #[serde(flatten)]
    pub health: LocatorReadHealth,
    #[serde(skip)]
    pub locator_scan: DeferredScanOutcome,
}
