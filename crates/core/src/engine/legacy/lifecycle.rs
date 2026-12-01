use super::{
    delivery_for,
    legacy_engine::{LegacyEngine, refusal},
    live_app::{LiveApp, not_running, started_ms},
    window_inventory,
};
use crate::snapshot::build_for_owners;
use crate::system::{
    app_lookup::{resolve_app, revalidate_app_for_mutation},
    launch_options::LaunchOptions,
};
use crate::wait::deadline::sleep;
use crate::{
    ActionResult, AppId, AppInfo, Deadline, Delivery, DeliverySemantics, EngineError, ErrorCode,
    NodeId, PlatformAdapter, RefusalCode, SnapshotOwner, TreeOptions,
};
use std::time::Duration;

const FIRST_WINDOW_APPEARANCE: Duration = Duration::from_secs(3);
const FIRST_WINDOW_ATTEMPT: Duration = Duration::from_secs(1);
const FIRST_WINDOW_POLL: Duration = Duration::from_millis(100);

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn launch_app(&self, name: &str, deadline: Deadline) -> Result<AppId, EngineError> {
        deadline.ensure_remaining()?;
        let lease = self.adapter.acquire_interaction_lease(deadline)?;
        let deadline = lease.deadline();
        deadline.ensure_remaining()?;
        let options = LaunchOptions {
            timeout_ms: deadline.remaining_ms(),
            ..LaunchOptions::default()
        };
        let launched = self.adapter.launch_app(name, &options, &lease);
        drop(lease);
        let app = match launched {
            Ok(launched) => self.launched_app(
                launched.app,
                launched.pid,
                launched.process_instance,
                deadline,
            )?,
            Err(error)
                if matches!(
                    error.disposition,
                    DeliverySemantics::DeliveredUnverified | DeliverySemantics::DeliveredVerified
                ) && matches!(error.code, ErrorCode::Timeout | ErrorCode::AppUnresponsive) =>
            {
                if deadline.is_expired() {
                    return Err(error.into());
                }
                resolve_app(Some(name), &self.adapter, deadline)
                    .ok()
                    .and_then(|info| {
                        let started = started_ms(&self.adapter, &info, deadline).ok()?;
                        LiveApp::new(info, started).ok().map(|live| live.id)
                    })
                    .ok_or(error)?
            }
            Err(error) => return Err(error.into()),
        };
        self.wait_for_first_window(&app, deadline);
        Ok(app)
    }

    fn launched_app(
        &self,
        name: String,
        pid: crate::ProcessId,
        process_instance: Option<String>,
        deadline: Deadline,
    ) -> Result<AppId, EngineError> {
        deadline.ensure_remaining()?;
        let fallback = AppInfo {
            name,
            pid,
            bundle_id: None,
            process_instance,
            presentation: None,
        };
        let live = self
            .adapter
            .list_apps(deadline)
            .ok()
            .and_then(|apps| apps.into_iter().find(|live| live.pid == fallback.pid));
        if let (Some(expected), Some(actual)) = (
            fallback.process_instance.as_deref(),
            live.as_ref()
                .and_then(|live| live.process_instance.as_deref()),
        ) && expected != actual
        {
            return Err(not_running(&fallback.name));
        }
        let info = live.unwrap_or(fallback);
        let started = started_ms(&self.adapter, &info, deadline)?;
        Ok(LiveApp::new(info, started)?.id)
    }

    fn wait_for_first_window(&self, app: &AppId, deadline: Deadline) {
        let appearance = deadline.capped(FIRST_WINDOW_APPEARANCE);
        let mut window_deadline = appearance;
        loop {
            if window_deadline.is_expired() {
                return;
            }
            let attempt = window_deadline.capped(FIRST_WINDOW_ATTEMPT);
            let windows = self
                .live_app(app, attempt)
                .and_then(|live| window_inventory::list(&self.adapter, &live.info, attempt));
            match windows {
                Ok(windows) => {
                    let target = windows
                        .iter()
                        .find(|window| window.state.is_focused)
                        .or_else(|| windows.first());
                    if let Some(window) = target {
                        window_deadline = deadline;
                        if build_for_owners(
                            &self.adapter,
                            &TreeOptions::default(),
                            vec![SnapshotOwner::Window(window.clone())],
                            deadline.capped(FIRST_WINDOW_ATTEMPT),
                        )
                        .is_ok()
                        {
                            break;
                        }
                    }
                }
                Err(error) if error.code == RefusalCode::AppNotFound => break,
                Err(_) => {}
            }
            sleep(window_deadline.remaining().min(FIRST_WINDOW_POLL));
        }
    }

    pub(super) fn quit_app(
        &self,
        app: &AppId,
        deadline: Deadline,
    ) -> Result<Delivery, EngineError> {
        let expected = self.live_app(app, deadline)?;
        if self.adapter.is_protected_process(&expected.info.name)
            || expected
                .info
                .bundle_id
                .as_deref()
                .is_some_and(|id| self.adapter.is_protected_process(id))
        {
            return Err(refusal(
                RefusalCode::PolicyDenied,
                "This process is protected",
            ));
        }
        let lease = self.adapter.acquire_interaction_lease(deadline)?;
        let live = revalidate_app_for_mutation(&self.adapter, &expected.info, lease.deadline())
            .map_err(|error| error.into_adapter_error())?;
        expected.verify(&self.adapter, lease.deadline())?;
        delivery_for::result(
            &live.name,
            self.adapter
                .close_app(&live, false, &lease)
                .map(|report| report.result),
        )
    }

    pub(super) fn focus_window(
        &self,
        app: &AppId,
        window: NodeId,
        deadline: Deadline,
    ) -> Result<Delivery, EngineError> {
        self.with_state(app, deadline, |live, state, _| {
            if !state.table.knows(window) {
                return Err(super::locate::stale());
            }
            let id = state
                .window_id(window)
                .ok_or_else(window_inventory::missing_window)?;
            let lease = self.adapter.acquire_interaction_lease(deadline)?;
            let info = window_inventory::list(&self.adapter, &live.info, lease.deadline())?
                .into_iter()
                .find(|info| info.id == id)
                .ok_or_else(window_inventory::missing_window)?;
            live.verify(&self.adapter, lease.deadline())?;
            if info.state.is_focused {
                return Ok(Delivery::NotDelivered {
                    signal: "window_already_focused".into(),
                });
            }
            delivery_for::result(
                &live.info.name,
                self.adapter.focus_window(&info, &lease).map(|()| {
                    ActionResult::delivered_unverified("window_focused").with_verified_delivery()
                }),
            )
        })
    }
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
