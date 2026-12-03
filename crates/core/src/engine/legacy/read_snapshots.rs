use super::{
    read_retry,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::snapshot::{SnapshotResult, build_for_owners_scanned};
use crate::wait::deadline::enter_scope;
use crate::{
    Deadline, EngineError, ErrorCode, NodeId, PlatformAdapter, SURFACE_RESOLUTION_TIMEOUT_KIND,
    SnapshotOwner, TreeOptions, Truncation, WindowSummary,
};
use std::time::Duration;

const BUSY_READ_CAP: Duration = Duration::from_secs(3);
const RETURN_RESERVE: Duration = Duration::from_millis(250);

pub(super) struct WindowSnapshots<'a> {
    pub(super) captured: Vec<(&'a WindowSummary, &'a str, SnapshotResult)>,
    pub(super) inaccessible: Vec<NodeId>,
    pub(super) truncated: Option<Truncation>,
    pub(super) locator_scan_complete: bool,
}

pub(super) fn read<'a>(
    adapter: &dyn PlatformAdapter,
    inventory: &'a WindowInventory,
    selection: WindowRead<'_>,
    deadline: Deadline,
    force_renderer_accessibility: bool,
) -> Result<WindowSnapshots<'a>, EngineError> {
    let allow_fallback = matches!(selection, WindowRead::Observation(_));
    let skip_inaccessible = matches!(
        selection,
        WindowRead::OnScreen | WindowRead::OnScreenForAction
    );
    let remaining = deadline.remaining();
    let initial_deadline = deadline.capped(remaining - RETURN_RESERVE.min(remaining / 4));
    let scan = selection.deferred_scan();
    let scan_requested = scan.is_some();
    let mut locator_scan_complete = scan_requested;
    let selected = selection.select(&inventory.summaries)?;
    let options = TreeOptions {
        include_bounds: true,
        max_depth: crate::refs::resolve_saved_ref::WHOLE_WINDOW_DEPTH,
        force_renderer_accessibility,
        ..TreeOptions::default()
    };
    let mut captured = Vec::with_capacity(selected.len());
    let mut inaccessible = Vec::new();
    let mut first_inaccessible = None;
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
        let mut last_retry_reason = None;
        let mut busy_deadline = None;
        let snapshot = read_retry::until_with_retry_budget(
            initial_deadline,
            "snapshot_retry",
            |attempt| {
                let _scope = enter_scope(Some(attempt));
                build_for_owners_scanned(
                    adapter,
                    &options,
                    vec![SnapshotOwner::Window(owner.clone())],
                    attempt,
                    scan.clone(),
                )
                .map_err(|error| error.into_adapter_error())
            },
            |budget, error| {
                if read_retry::cg_stalled_adapter(error) {
                    return budget.capped(Duration::ZERO);
                }
                if !allow_fallback || error.code == ErrorCode::AppNotFound {
                    return budget;
                }
                let kind = match read_retry::timeout_kind(error) {
                    Some(SURFACE_RESOLUTION_TIMEOUT_KIND) => SURFACE_RESOLUTION_TIMEOUT_KIND,
                    _ => "app_unresponsive",
                };
                last_retry_reason = Some(format!("{kind}: {}", error.message));
                *busy_deadline.get_or_insert_with(|| {
                    budget.capped(BUSY_READ_CAP.min(deadline.remaining() / 2))
                })
            },
        );
        match snapshot {
            Ok(snapshot) => {
                locator_scan_complete &= !scan_requested || snapshot.notes.locator_scan_complete;
                captured.push((summary, window_id.as_str(), snapshot));
            }
            Err(error)
                if skip_inaccessible
                    && error.code == ErrorCode::ActionNotSupported
                    && error
                        .details
                        .as_ref()
                        .and_then(|details| details["kind"].as_str())
                        == Some("window_without_accessibility_element") =>
            {
                inaccessible.push(summary.id);
                first_inaccessible.get_or_insert(error);
            }
            Err(error) => {
                if read_retry::cg_stalled_adapter(&error) {
                    return Err(error.into());
                }
                if deadline.is_expired()
                    || busy_deadline.is_none_or(|budget| !budget.is_expired())
                    || error.code == ErrorCode::AppNotFound
                {
                    return Err(error.into());
                }
                let Some(reason) = last_retry_reason
                    .filter(|_| read_retry::retryable(&error) || error.code == ErrorCode::Timeout)
                else {
                    return Err(error.into());
                };
                truncated = Some(Truncation {
                    nodes_read: 0,
                    reason,
                });
                captured.clear();
                break;
            }
        }
    }
    if captured.is_empty()
        && let Some(error) = first_inaccessible
    {
        return Err(error.into());
    }
    Ok(WindowSnapshots {
        captured,
        inaccessible,
        truncated: truncated.clone(),
        locator_scan_complete: scan_requested && locator_scan_complete && truncated.is_none(),
    })
}

#[cfg(test)]
#[path = "read_snapshots_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "read_snapshots_regression_tests.rs"]
mod regression_tests;
