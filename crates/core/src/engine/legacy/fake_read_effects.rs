use crate::{AdapterError, Deadline, ErrorCode, ProcessId, WindowInfo};
use std::collections::{HashMap, VecDeque};

#[derive(Default)]
pub(super) struct FakeReadEffects {
    pub(super) inventory_errors: VecDeque<(AdapterError, bool)>,
    pub(super) inventory_reads: usize,
    pub(super) cached_windows: Vec<WindowInfo>,
    pub(super) accessibility_windows: Vec<WindowInfo>,
    pub(super) accessibility_read_time: std::time::Duration,
    pub(super) accessibility_error: Option<AdapterError>,
    pub(super) snapshot_errors: VecDeque<AdapterError>,
    pub(super) menubar_errors: VecDeque<AdapterError>,
    pub(super) menubar_error: Option<AdapterError>,
    pub(super) menubar_reads: usize,
    pub(super) other_processes: HashMap<ProcessId, Result<Option<u64>, AdapterError>>,
}

impl FakeReadEffects {
    pub(super) fn process_started_ms(
        &self,
        pid: ProcessId,
        deadline: Deadline,
    ) -> Result<Option<u64>, AdapterError> {
        let result = self.other_processes.get(&pid).cloned().unwrap_or(Ok(None));
        if result
            .as_ref()
            .is_err_and(|error| error.code == ErrorCode::Timeout)
        {
            crate::wait::deadline::sleep(deadline.remaining());
        }
        result
    }

    pub(super) fn next_inventory_error(&mut self, deadline: Deadline) -> Option<AdapterError> {
        self.inventory_reads += 1;
        let (error, spend_attempt) = self.inventory_errors.pop_front()?;
        if spend_attempt {
            crate::wait::deadline::sleep(deadline.remaining());
        }
        Some(error)
    }
}
