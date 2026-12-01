use crate::{AdapterError, WindowInfo};
use std::{collections::VecDeque, time::Duration};

#[derive(Default)]
pub(super) struct FakeAxInventory {
    pub(super) windows: Vec<WindowInfo>,
    pub(super) delay: Duration,
    pub(super) errors: VecDeque<AdapterError>,
    pub(super) process_exits: bool,
}
