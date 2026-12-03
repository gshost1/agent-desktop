use super::{delivery_for, live_app::LiveApp, locate, window_inventory};
use crate::engine::identity::node_table::NodeTable;
use crate::{
    AdapterError, CommandContext, Deadline, Delivery, EngineError, ErrorCode, InteractionLease,
    KeyCombo, NodeId, PlatformAdapter, ProcessIdentity,
};

pub(super) fn focused_window(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    table: &mut NodeTable,
    deadline: Deadline,
) -> Result<Option<NodeId>, EngineError> {
    window_inventory::list(adapter, &live.info, deadline)?
        .into_iter()
        .find(|window| window.state.is_focused)
        .map(|window| window_inventory::assign_window(table, live.id.pid, &window.id))
        .transpose()
}

pub(super) fn deliver(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    window: Option<&str>,
    combo: &KeyCombo,
    lease: &InteractionLease,
) -> Result<Delivery, EngineError> {
    let policy = CommandContext::default().physical_input_policy();
    if let Some(window) = window {
        let info = window_inventory::list(adapter, &live.info, lease.deadline())?
            .into_iter()
            .find(|info| info.id == window)
            .ok_or_else(locate::stale)?;
        if !info.state.is_focused {
            return delivery_for::result(
                &live.info.name,
                adapter.press_key_for_window(&info, combo, policy, lease),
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
    let result = adapter.press_key_for_app(process, combo, policy, lease);
    delivery_for::result(&live.info.name, result)
}

pub(super) fn deliver_text(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    text: &str,
    lease: &InteractionLease,
) -> Result<Delivery, EngineError> {
    let instance = live.info.process_instance.as_deref().ok_or_else(|| {
        AdapterError::new(
            ErrorCode::AppUnresponsive,
            "No application process identity",
        )
        .unsent()
    })?;
    let process = ProcessIdentity::new(live.info.pid, instance);
    let policy = CommandContext::default().physical_input_policy();
    delivery_for::result(
        &live.info.name,
        adapter.type_text_for_app(process, text, policy, lease),
    )
}

pub(super) fn prepare(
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
