use agent_desktop_core::{AdapterError, Deadline};

pub(crate) const CLOSE_BUDGET_MS: u64 = 250;

/// Cancellation is recovery work after the command may have spent its whole budget, so it is deliberately
/// detached from the inherited command deadline.
pub(crate) fn close_deadline() -> Result<Deadline, AdapterError> {
    Deadline::detached_after(CLOSE_BUDGET_MS)
}

#[cfg(test)]
#[path = "menu_close_deadline_tests.rs"]
mod tests;
