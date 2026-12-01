use crate::adapter::accessibility_window::AccessibilityWindow;
use crate::{AdapterError, Deadline, WindowInfo};
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::Duration,
};

#[derive(Default)]
pub(super) struct FakeAxInventory {
    pub(super) windows: Vec<WindowInfo>,
    pub(super) surface_kinds: HashMap<String, String>,
    pub(super) delay: Duration,
    pub(super) errors: VecDeque<AdapterError>,
    pub(super) process_exits: bool,
}

impl FakeAxInventory {
    pub(super) fn list(
        &mut self,
        started_ms: &Mutex<Option<u64>>,
        deadline: Deadline,
    ) -> Result<Vec<WindowInfo>, AdapterError> {
        crate::wait::deadline::sleep(self.delay.min(deadline.remaining()));
        deadline.ensure_remaining()?;
        if self.process_exits {
            *started_ms.lock().unwrap() = None;
        }
        if let Some(error) = self.errors.pop_front() {
            return Err(error);
        }
        Ok(self.windows.clone())
    }

    pub(super) fn list_with_kinds(
        &mut self,
        started_ms: &Mutex<Option<u64>>,
        deadline: Deadline,
    ) -> Result<Vec<AccessibilityWindow>, AdapterError> {
        Ok(self
            .list(started_ms, deadline)?
            .into_iter()
            .map(|info| AccessibilityWindow {
                surface_kind: self.surface_kinds.get(&info.id).cloned(),
                info,
            })
            .collect())
    }
}
