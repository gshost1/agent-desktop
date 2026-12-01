use super::{
    read_retry,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::snapshot::{SnapshotResult, build_for_owners};
use crate::{
    Deadline, EngineError, ErrorCode, PlatformAdapter, SnapshotOwner, TreeOptions, Truncation,
    WindowSummary,
};
use std::time::Duration;

const RECONCILE_RESERVE: Duration = Duration::from_millis(250);
const BUSY_REASON: &str = "app_unresponsive: ";

pub(super) struct WindowSnapshots<'a> {
    pub(super) captured: Vec<(&'a WindowSummary, &'a str, SnapshotResult)>,
    pub(super) truncated: Option<Truncation>,
}

pub(super) fn read<'a>(
    adapter: &dyn PlatformAdapter,
    inventory: &'a WindowInventory,
    selection: WindowRead<'_>,
    deadline: Deadline,
    force_renderer_accessibility: bool,
) -> Result<WindowSnapshots<'a>, EngineError> {
    let allow_fallback = matches!(selection, WindowRead::Observation(_));
    let capture_deadline = if allow_fallback {
        let remaining = deadline.remaining();
        deadline.capped(remaining - RECONCILE_RESERVE.min(remaining / 4))
    } else {
        deadline
    };
    let selected = selection.select(&inventory.summaries)?;
    let options = TreeOptions {
        include_bounds: true,
        max_depth: crate::refs::resolve_saved_ref::WHOLE_WINDOW_DEPTH,
        force_renderer_accessibility,
        ..TreeOptions::default()
    };
    let mut captured = Vec::with_capacity(selected.len());
    let mut truncated = None;
    for summary in selected {
        let window_id = &inventory
            .bindings
            .iter()
            .find(|binding| binding.id == summary.id)
            .ok_or_else(window_inventory::missing_window)?
            .window_id;
        let owner = inventory
            .infos
            .iter()
            .find(|info| &info.id == window_id)
            .ok_or_else(window_inventory::missing_window)?;
        let mut last_busy = None;
        let snapshot = read_retry::until(capture_deadline, |attempt| {
            build_for_owners(
                adapter,
                &options,
                vec![SnapshotOwner::Window(owner.clone())],
                attempt,
            )
            .map_err(|error| {
                let error = error.into_adapter_error();
                if allow_fallback
                    && read_retry::retryable(&error)
                    && error.code != ErrorCode::AppNotFound
                {
                    last_busy = Some(error.message.clone());
                }
                error
            })
        });
        match snapshot {
            Ok(snapshot) => captured.push((summary, window_id.as_str(), snapshot)),
            Err(error) => {
                if deadline.is_expired()
                    || !capture_deadline.is_expired()
                    || error.code == ErrorCode::AppNotFound
                {
                    return Err(error.into());
                }
                let Some(message) = last_busy
                    .filter(|_| read_retry::retryable(&error) || error.code == ErrorCode::Timeout)
                else {
                    return Err(error.into());
                };
                truncated = Some(Truncation {
                    nodes_read: 0,
                    reason: format!("{BUSY_REASON}{message}"),
                });
                captured.clear();
                break;
            }
        }
    }
    Ok(WindowSnapshots {
        captured,
        truncated,
    })
}

pub(super) fn is_inventory_only(truncated: Option<&Truncation>) -> bool {
    truncated.is_some_and(|truncated| truncated.reason.starts_with(BUSY_REASON))
}

#[cfg(test)]
#[path = "read_snapshots_tests.rs"]
mod tests;
