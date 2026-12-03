use super::{
    app_state::LegacyAppState,
    degraded_inventory, inventory_model,
    live_app::{LiveApp, before_verification},
    read_menubar, read_reconcile, read_retry, read_snapshots,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::engine::identity::read_scope::ReadScope;
use crate::{AppModel, Deadline, EngineError, NodeId, PlatformAdapter, RefusalCode};
use std::collections::HashSet;
use std::time::Duration;
const MAX_STALE_READS: u32 = 3;
const FINAL_AX_READ_RESERVE: Duration = Duration::from_millis(150);
#[derive(Debug)]
pub(super) struct ReadResult {
    pub(super) model: AppModel,
    pub(super) focused: Option<NodeId>,
    pub(super) committed: bool,
    pub(super) locator_scan_complete: bool,
    pub(super) locator_scan_ambiguous: bool,
}

pub(super) fn read(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    selection: WindowRead<'_>,
    deadline: Deadline,
) -> Result<ReadResult, EngineError> {
    WindowReader {
        adapter,
        app,
        selection,
        deadline,
    }
    .read(state)
}

struct WindowReader<'a> {
    adapter: &'a dyn PlatformAdapter,
    app: &'a LiveApp,
    selection: WindowRead<'a>,
    deadline: Deadline,
}

impl WindowReader<'_> {
    fn read(self, state: &mut LegacyAppState) -> Result<ReadResult, EngineError> {
        let result = window_inventory::list_for_model(
            self.adapter,
            &self.app.info,
            self.inventory_deadline(),
        )
        .and_then(|infos| {
            window_inventory::bind(
                self.adapter,
                &mut state.table,
                &self.app.info,
                infos,
                self.deadline,
            )
        })
        .and_then(|inventory| self.capture(state, inventory));
        match result {
            Err(error) if read_retry::cg_stalled(&error) => self.read_accessibility(state, error),
            result => result,
        }
    }

    fn inventory_deadline(&self) -> Deadline {
        let deadline = before_verification(self.deadline);
        if !matches!(
            self.selection,
            WindowRead::AfterAction {
                final_read: true,
                ..
            }
        ) {
            return deadline;
        }
        let remaining = deadline.remaining();
        let ax_reserve = FINAL_AX_READ_RESERVE.min(remaining / 2);
        deadline.capped(remaining - ax_reserve)
    }

    fn read_accessibility(
        &self,
        state: &mut LegacyAppState,
        mut cg_error: EngineError,
    ) -> Result<ReadResult, EngineError> {
        if let Some(details) = cg_error
            .details
            .as_mut()
            .and_then(serde_json::Value::as_object_mut)
        {
            details.insert("retryable".into(), true.into());
        }
        let windows = self
            .adapter
            .list_accessibility_windows(&self.app.info, before_verification(self.deadline));
        self.verify_for_accessibility(&cg_error)?;
        let windows = windows.ok().filter(|windows| {
            window_inventory::valid_accessibility_windows(windows, &self.app.info)
        });
        let observation = matches!(self.selection, WindowRead::Observation(_));
        let Some(windows) = windows.filter(|windows| {
            !windows.is_empty() || !matches!(self.selection, WindowRead::AfterAction { .. })
        }) else {
            if observation {
                return degraded_inventory::retain_known(self.adapter, self.app, state);
            }
            return Err(cg_error);
        };
        let inventory =
            window_inventory::bind_accessibility(&mut state.table, &self.app.info, windows)?;
        let result = self.capture(state, inventory);
        match result {
            Err(error)
                if observation
                    || matches!(
                        error.code,
                        RefusalCode::WindowNotFound | RefusalCode::AppNotFound
                    ) =>
            {
                self.verify_for_accessibility(&cg_error)?;
                if observation {
                    degraded_inventory::retain_known(self.adapter, self.app, state)
                } else {
                    Err(cg_error)
                }
            }
            result => result,
        }
    }

    fn verify_for_accessibility(&self, cg_error: &EngineError) -> Result<(), EngineError> {
        self.app
            .verify(self.adapter, self.deadline)
            .map_err(|error| {
                if error.code == RefusalCode::AppNotFound {
                    error
                } else {
                    cg_error.clone()
                }
            })
    }

    fn capture(
        &self,
        state: &mut LegacyAppState,
        mut inventory: WindowInventory,
    ) -> Result<ReadResult, EngineError> {
        let adapter = self.adapter;
        let app = self.app;
        let selection = self.selection.clone();
        let deadline = self.deadline;
        let refresh_menubar = selection.clone().needs_menubar();
        let force_renderer_accessibility = state.renderer.request_accessibility(
            adapter,
            app,
            !inventory.summaries.is_empty(),
            deadline,
        );
        let snapshots = read_snapshots::read(
            adapter,
            &inventory,
            selection.clone(),
            if inventory.accessibility_only {
                before_verification(deadline)
            } else {
                deadline
            },
            force_renderer_accessibility,
        )?;
        let locator_scan_complete = snapshots.locator_scan_complete;
        let locator_scan_ambiguous = snapshots.locator_scan_ambiguous;
        app.verify(adapter, deadline)?;
        let focused = inventory
            .summaries
            .iter()
            .find(|summary| summary.focused)
            .map(|summary| summary.id);
        if let Some(truncated) = snapshots.truncated {
            deadline.ensure_remaining()?;
            if inventory.accessibility_only {
                return degraded_inventory::retain_known(adapter, app, state);
            }
            state.observation_busy = true;
            let model =
                inventory_model::truncated(app, state.history.latest(), &inventory, truncated);
            state.windows = inventory.bindings;
            return Ok(ReadResult {
                model,
                focused,
                committed: false,
                locator_scan_complete,
                locator_scan_ambiguous,
            });
        }
        let menubar = if refresh_menubar {
            let remaining = deadline.remaining();
            let menubar_deadline = deadline.capped(Duration::from_millis(400).min(remaining / 2));
            read_menubar::read(adapter, app, menubar_deadline, force_renderer_accessibility).ok()
        } else {
            None
        };
        let refreshed_menubar = menubar.is_some();
        let scope = ReadScope::windows(
            app.id.pid,
            snapshots
                .captured
                .iter()
                .map(|(_, key, _)| (*key).to_owned())
                .collect(),
        );
        let query_windows = (inventory.accessibility_only
            && matches!(
                selection,
                WindowRead::One(_)
                    | WindowRead::ForAction { .. }
                    | WindowRead::OnScreen
                    | WindowRead::OnScreenScan { .. }
                    | WindowRead::OnScreenForAction
            ))
        .then(|| {
            snapshots
                .captured
                .iter()
                .map(|(summary, _, _)| summary.id)
                .collect::<HashSet<_>>()
        });
        let ephemeral = snapshots.ephemeral;
        let mut model =
            read_reconcile::reconcile(state, app.id.clone(), &inventory, snapshots, menubar)?;
        if !ephemeral || inventory.accessibility_only {
            state.observation_busy = inventory.accessibility_only;
        }
        if inventory.accessibility_only {
            for binding in state.windows.drain(..) {
                if !inventory
                    .bindings
                    .iter()
                    .any(|current| current.id == binding.id)
                {
                    inventory.bindings.push(binding);
                }
            }
        }
        state.windows = inventory.bindings;
        let keep = state.refs.iter().map(|binding| binding.id).collect();
        if !ephemeral {
            state
                .table
                .retain_after_read(&scope, &state.history, &keep, MAX_STALE_READS);
        }
        if let Some(read) = query_windows {
            if !refreshed_menubar {
                model.menubar = None;
            }
            model.windows.retain(|window| {
                inventory
                    .summaries
                    .iter()
                    .any(|summary| summary.id == window.id)
            });
            for window in &mut model.windows {
                if !read.contains(&window.id) {
                    window.body.items.clear();
                }
            }
        }
        Ok(ReadResult {
            model,
            focused,
            committed: !ephemeral,
            locator_scan_complete,
            locator_scan_ambiguous,
        })
    }
}

#[cfg(test)]
#[path = "read_window_tests.rs"]
mod tests;
