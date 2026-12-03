use super::menu_segment_walk::{SegmentLevel, needs_hydration};
use agent_desktop_core::{AdapterError, Deadline};
use std::time::Duration;

pub(crate) const ITEM_POLL: Duration = Duration::from_millis(25);
pub(crate) const ITEM_HYDRATE_CAP: Duration = Duration::from_millis(1_000);

/// Reads an open menu again while its items are still materializing. Two equal complete reads prove the
/// current item list, so a segment missing from it is refused without spending the rest of the window.
pub(crate) fn hydrate_missing_segment<T>(
    segment: &str,
    deadline: Deadline,
    mut read: impl FnMut() -> Result<SegmentLevel<T>, AdapterError>,
    mut elapsed: impl FnMut() -> Duration,
    mut pause: impl FnMut(Duration),
) -> Result<SegmentLevel<T>, AdapterError> {
    let budget = hydration_budget(deadline);
    let mut previous_titles = None;
    loop {
        let level = read()?;
        if !needs_hydration(&level.titles, segment) {
            return Ok(level);
        }
        let stable = previous_titles.as_ref() == Some(&level.titles);
        if stable || elapsed() >= budget {
            return Ok(level);
        }
        let pause_for = deadline.remaining().min(ITEM_POLL);
        if pause_for.is_zero() {
            return Ok(level);
        }
        previous_titles = Some(level.titles.clone());
        pause(pause_for);
    }
}

/// Lazy menu materialization gets only a quarter of the command that remains, capped at one second.
pub(crate) fn hydration_budget(deadline: Deadline) -> Duration {
    ITEM_HYDRATE_CAP.min(deadline.remaining() / 4)
}

#[cfg(test)]
#[path = "menu_level_hydration_tests.rs"]
mod tests;
