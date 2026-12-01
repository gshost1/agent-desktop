use super::list;
use crate::adapter::{ActionOps, InputOps, ObservationOps, SystemOps};
use crate::engine::legacy::fake_adapter::{app, window};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AdapterError, Deadline, RefusalCode, SURFACE_RESOLUTION_TIMEOUT_KIND, WindowFilter, WindowInfo,
};
use std::{sync::Mutex, time::Duration};

struct SlowInventory {
    latency: Duration,
    budgets_ms: Mutex<Vec<u64>>,
}

impl ObservationOps for SlowInventory {
    fn list_windows(
        &self,
        _filter: &WindowFilter,
        deadline: Deadline,
    ) -> Result<Vec<WindowInfo>, AdapterError> {
        let budget = deadline.remaining();
        self.budgets_ms
            .lock()
            .unwrap()
            .push(deadline.remaining_ms());
        sleep(budget.min(self.latency));
        if self.latency >= budget {
            return Err(AdapterError::timeout("AX window state read timed out")
                .with_details(serde_json::json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND })));
        }
        Ok(vec![window("w-1", "Main", true)])
    }
}

impl ActionOps for SlowInventory {}
impl InputOps for SlowInventory {}
impl SystemOps for SlowInventory {}

#[test]
fn an_inventory_read_that_needs_1200_ms_succeeds_on_the_second_attempt() {
    let clock = VirtualClock::freeze();
    let adapter = SlowInventory {
        latency: Duration::from_millis(1_200),
        budgets_ms: Mutex::default(),
    };
    let deadline = Deadline::after(5_000).unwrap();

    assert_eq!(list(&adapter, &app(), deadline).unwrap().len(), 1);
    assert_eq!(*adapter.budgets_ms.lock().unwrap(), [1_000, 2_000]);
    assert_eq!(clock.elapsed(), Duration::from_millis(2_350));
}

#[test]
fn a_stalled_inventory_uses_the_remaining_budget_on_the_final_attempt() {
    let clock = VirtualClock::freeze();
    let adapter = SlowInventory {
        latency: Duration::from_secs(60),
        budgets_ms: Mutex::default(),
    };
    let deadline = Deadline::after(7_400).unwrap();

    let error = list(&adapter, &app(), deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(*adapter.budgets_ms.lock().unwrap(), [1_000, 2_000, 4_100]);
    assert_eq!(clock.elapsed(), Duration::from_millis(7_400));
}
