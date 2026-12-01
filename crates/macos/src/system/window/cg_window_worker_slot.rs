use std::{sync::mpsc::Sender, time::Instant};

use super::Job;

#[derive(Default)]
pub(super) struct WorkerSlot {
    pub(super) jobs: Option<Sender<Job>>,
    pub(super) generation: u64,
    pub(super) running_since: Option<Instant>,
    pub(super) orphaned: bool,
}
