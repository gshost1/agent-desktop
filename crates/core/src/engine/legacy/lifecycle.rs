use super::{
    delivery_for,
    legacy_engine::{LegacyEngine, refusal},
    live_app::{LiveApp, before_verification, not_running, started_ms},
    read_retry, window_inventory,
};
use crate::snapshot::build_for_owners;
use crate::system::{
    app_lookup::{resolve_app, revalidate_app_for_mutation},
    launch_options::LaunchOptions,
    launch_presentation::LaunchPresentation,
};
use crate::wait::deadline::{enter_scope, sleep};
use crate::{
    ActionResult, AdapterError, AppId, AppInfo, Deadline, Delivery, DeliverySemantics, EngineError,
    ErrorCode, NodeId, PlatformAdapter, ProcessIdentity, RefusalCode, SnapshotOwner, TreeOptions,
};
use std::time::Duration;

const FIRST_WINDOW_APPEARANCE: Duration = Duration::from_secs(3);
const FIRST_WINDOW_ATTEMPT: Duration = Duration::from_secs(1);
const FIRST_WINDOW_POLL: Duration = Duration::from_millis(100);
const RETURN_RESERVE: Duration = Duration::from_millis(750);

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn launch_app(&self, name: &str, deadline: Deadline) -> Result<AppId, EngineError> {
        deadline.ensure_remaining()?;
        let launch_deadline = before_return_reserve(deadline);
        let lease = self.adapter.acquire_interaction_lease(launch_deadline)?;
        lease.deadline().ensure_remaining()?;
        let options = LaunchOptions {
            timeout_ms: lease.deadline().remaining_ms().max(1),
            presentation: LaunchPresentation {
                activate: true,
                ..LaunchPresentation::default()
            },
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
            Err(error) if recoverable_launch_error(&error) => {
                self.recovered_launch_app(name, error, deadline)?
            }
            Err(error) => return Err(error.into()),
        };
        self.wait_for_first_window(&app, launch_deadline);
        app.verify(&self.adapter, deadline)?;
        Ok(app.id)
    }

    fn recovered_launch_app(
        &self,
        name: &str,
        error: AdapterError,
        deadline: Deadline,
    ) -> Result<LiveApp, AdapterError> {
        if deadline.is_expired() {
            return Err(error);
        }
        let app = resolve_app(Some(name), &self.adapter, deadline)
            .ok()
            .and_then(|info| {
                let started = started_ms(&self.adapter, &info, deadline).ok()?;
                LiveApp::new(info, started).ok()
            })
            .ok_or(error)?;
        if app.info.process_instance.is_none() {
            return Err(AdapterError::new(
                ErrorCode::AppUnresponsive,
                "Recovered application has no exact process instance for activation verification",
            ));
        }
        self.verify_recovered_activation(&app, deadline)?;
        Ok(app)
    }

    fn verify_recovered_activation(
        &self,
        app: &LiveApp,
        deadline: Deadline,
    ) -> Result<(), AdapterError> {
        let instance =
            app.info.process_instance.clone().ok_or_else(|| {
                AdapterError::internal("Recovered application identity is missing")
            })?;
        let lease = self
            .adapter
            .acquire_interaction_lease(before_verification(deadline))?;
        self.adapter
            .focus_app(ProcessIdentity::new(app.info.pid, instance), &lease)
    }

    fn launched_app(
        &self,
        name: String,
        pid: crate::ProcessId,
        process_instance: Option<String>,
        deadline: Deadline,
    ) -> Result<LiveApp, EngineError> {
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
            .list_apps(before_return_reserve(deadline))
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
        LiveApp::new(info, started)
    }

    fn wait_for_first_window(&self, app: &LiveApp, deadline: Deadline) {
        let window_deadline = deadline.capped(FIRST_WINDOW_APPEARANCE);
        let _timing = crate::EngineTiming::start("launch_window_settle", window_deadline);
        while !window_deadline.is_expired() {
            let attempt = window_deadline.capped(FIRST_WINDOW_ATTEMPT);
            let windows = window_inventory::list(&self.adapter, &app.info, attempt);
            match windows {
                Ok(windows) => {
                    let target = windows
                        .iter()
                        .find(|window| window.state.is_focused)
                        .or_else(|| windows.first());
                    if let Some(window) = target {
                        let attempt = window_deadline.capped(FIRST_WINDOW_ATTEMPT);
                        let _scope = enter_scope(Some(attempt));
                        if build_for_owners(
                            &self.adapter,
                            &TreeOptions::default(),
                            vec![SnapshotOwner::Window(window.clone())],
                            attempt,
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

fn recoverable_launch_error(error: &AdapterError) -> bool {
    if error
        .details
        .as_ref()
        .and_then(|details| details["kind"].as_str())
        == Some("focus_verification")
    {
        return false;
    }
    read_retry::window_pending_timeout(error)
        || (matches!(
            error.disposition,
            DeliverySemantics::DeliveredUnverified | DeliverySemantics::DeliveredVerified
        ) && matches!(error.code, ErrorCode::Timeout | ErrorCode::AppUnresponsive))
}

fn before_return_reserve(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    deadline.capped(remaining - RETURN_RESERVE.min(remaining / 4))
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
