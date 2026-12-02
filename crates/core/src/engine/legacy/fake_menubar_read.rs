use crate::AdapterError;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct FakeMenubarRead {
    pub(super) errors: VecDeque<AdapterError>,
    pub(super) error: Option<AdapterError>,
    pub(super) count: usize,
    pub(super) budgets: Vec<u64>,
}
