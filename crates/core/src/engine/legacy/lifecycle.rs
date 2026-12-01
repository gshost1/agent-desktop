use super::{
    delivery_for,
    legacy_engine::{LegacyEngine, refusal},
    live_app::{LiveApp, started_ms},
    window_inventory,
};
use crate::system::{app_lookup::revalidate_app_for_mutation, launch_options::LaunchOptions};
use crate::{
    ActionResult, AppId, AppInfo, Deadline, Delivery, EngineError, NodeId, PlatformAdapter,
    RefusalCode,
};

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn launch_app(&self, name: &str, deadline: Deadline) -> Result<AppId, EngineError> {
        deadline.ensure_remaining()?;
        let lease = self.adapter.acquire_interaction_lease(deadline)?;
        deadline.ensure_remaining()?;
        let options = LaunchOptions {
            timeout_ms: deadline.remaining_ms(),
            ..LaunchOptions::default()
        };
        let launched = self.adapter.launch_app(name, &options, &lease)?;
        let fallback = AppInfo {
            name: launched.app,
            pid: launched.pid,
            bundle_id: None,
            process_instance: launched.process_instance,
            presentation: None,
        };
        let live = self.adapter.list_apps(deadline).ok().and_then(|apps| {
            apps.into_iter().find(|live| {
                live.pid == fallback.pid
                    && fallback
                        .process_instance
                        .as_ref()
                        .is_none_or(|instance| live.process_instance.as_ref() == Some(instance))
            })
        });
        let info = live.unwrap_or(fallback);
        let started = started_ms(&self.adapter, &info, deadline)?;
        Ok(LiveApp::new(info, started)?.id)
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
            delivery_for::result(self.adapter.focus_window(&info, &lease).map(|()| {
                ActionResult::delivered_unverified("window_focused").with_verified_delivery()
            }))
        })
    }
}
