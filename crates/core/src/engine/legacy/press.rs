use super::{delivery_for, live_app::LiveApp, locate, window_inventory};
use crate::{
    AdapterError, CommandContext, Deadline, Delivery, EngineError, ErrorCode, InteractionLease,
    KeyCombo, PlatformAdapter, ProcessIdentity,
};

pub(super) fn app(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    combo: &KeyCombo,
    deadline: Deadline,
) -> Result<Delivery, EngineError> {
    let instance = live.info.process_instance.as_deref().ok_or_else(|| {
        AdapterError::new(
            ErrorCode::AppUnresponsive,
            "No application process identity",
        )
        .unsent()
    })?;
    let lease = prepare(adapter, live, deadline)?;
    let process = ProcessIdentity::new(live.info.pid, instance);
    let result = adapter.press_key_for_app(
        process,
        combo,
        CommandContext::default().physical_input_policy(),
        &lease,
    );
    delivery_for::result(&live.info.name, result)
}

pub(super) fn window(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    window: Option<&str>,
    combo: &KeyCombo,
    deadline: Deadline,
) -> Result<Delivery, EngineError> {
    let info = window_inventory::list(adapter, &live.info, deadline)?
        .into_iter()
        .find(|info| window.map_or(info.state.is_focused, |id| info.id == id))
        .ok_or_else(|| match window {
            Some(_) => locate::stale(),
            None => window_inventory::missing_window(),
        })?;
    let lease = prepare(adapter, live, deadline)?;
    delivery_for::result(
        &live.info.name,
        adapter.press_key_for_window(
            &info,
            combo,
            CommandContext::default().physical_input_policy(),
            &lease,
        ),
    )
}

fn prepare(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    deadline: Deadline,
) -> Result<InteractionLease, EngineError> {
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)
        .map_err(AdapterError::unsent)?;
    adapter
        .prepare_keyboard_input()
        .map_err(AdapterError::unsent)?;
    live.verify(adapter, lease.deadline())?;
    Ok(lease)
}
