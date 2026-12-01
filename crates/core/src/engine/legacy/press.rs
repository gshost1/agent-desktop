use super::{delivery_for, live_app::LiveApp, locate, window_inventory};
use crate::{
    AdapterError, CommandContext, Deadline, Delivery, EngineError, ErrorCode, InteractionLease,
    KeyCombo, PlatformAdapter, ProcessIdentity,
};

pub(super) fn deliver(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    window: Option<&str>,
    combo: &KeyCombo,
    deadline: Deadline,
) -> Result<Delivery, EngineError> {
    let lease = prepare(adapter, live, deadline)?;
    let policy = CommandContext::default().physical_input_policy();
    if let Some(window) = window {
        let info = window_inventory::list(adapter, &live.info, lease.deadline())?
            .into_iter()
            .find(|info| info.id == window)
            .ok_or_else(locate::stale)?;
        if !info.state.is_focused {
            return delivery_for::result(
                &live.info.name,
                adapter.press_key_for_window(&info, combo, policy, &lease),
            );
        }
    }
    let instance = live.info.process_instance.as_deref().ok_or_else(|| {
        AdapterError::new(
            ErrorCode::AppUnresponsive,
            "No application process identity",
        )
        .unsent()
    })?;
    let process = ProcessIdentity::new(live.info.pid, instance);
    let result = adapter.press_key_for_app(process, combo, policy, &lease);
    delivery_for::result(&live.info.name, result)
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

#[cfg(test)]
#[path = "press_tests.rs"]
mod tests;
