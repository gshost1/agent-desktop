use super::{
    action_for, app_state::LegacyAppState, delivery_for, legacy_engine::LegacyEngine, locate,
    model_walk, read_window, window_inventory,
};
use crate::wait::deadline::{enter_scope, now};
use crate::{
    Action, ActionOutcome, AppId, AppModel, ChangeSet, ChangesSince, CommandContext, Deadline,
    Delivery, EngineAction, EngineError, NodeId, PlatformAdapter, Readback, RefusalCode, ScrollTo,
    Settle, Target,
};
use std::time::Duration;

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn act_on(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        deadline: Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        self.with_state(app, deadline, |live, state, file| {
            let before = match target {
                Target::Id { id } => {
                    action_for::entry(state, *id)?;
                    let window = state
                        .history
                        .latest()
                        .and_then(|model| model_walk::window_of(model, *id));
                    read_window::refresh(&self.adapter, live, state, window, deadline)?
                }
                Target::Locate { locator } => {
                    read_window::refresh_locator(&self.adapter, live, state, locator, deadline)?
                }
                Target::Block { .. } => {
                    let window = state
                        .history
                        .latest()
                        .and_then(|model| locate::window_hint(model, &state.descriptions, target));
                    read_window::refresh_or_default(&self.adapter, live, state, window, deadline)?
                }
            };
            state.save(file)?;
            let id = locate::resolve(&before, &state.descriptions, target)?;
            if matches!(target, Target::Block { .. }) {
                let EngineAction::Scroll {
                    to: ScrollTo::Into { id: child },
                } = action
                else {
                    return Err(action_for::unsupported(
                        "Action requires an actionable element",
                    ));
                };
                if !model_walk::inside(&before, id, *child) {
                    return Err(action_for::unsupported(
                        "Scroll destination is outside the target block",
                    ));
                }
            } else {
                action_for::entry(state, id)?;
            }
            let (dispatch_id, mapped) =
                action_for::action(&self.adapter, &before, state, id, action)?;
            let entry = action_for::entry(state, dispatch_id)?;
            let window = model_walk::window_of(&before, dispatch_id);
            let adapter_window = window.and_then(|id| state.window_id(id));
            live.verify(&self.adapter, deadline)?;
            let context = CommandContext::default();
            let _scope = enter_scope(Some(deadline));
            let delivery = match (action, &mapped) {
                (
                    EngineAction::Press {
                        in_target: false, ..
                    },
                    Action::PressKey(combo),
                ) => {
                    let info = window_inventory::list(&self.adapter, &live.info, deadline)?
                        .into_iter()
                        .find(|info| Some(info.id.as_str()) == adapter_window)
                        .ok_or_else(window_inventory::missing_window)?;
                    let lease =
                        crate::ref_action::ref_action_wait::acquire_lease(&self.adapter, deadline)
                            .map_err(crate::AdapterError::unsent)?;
                    self.adapter
                        .prepare_keyboard_input()
                        .map_err(crate::AdapterError::unsent)?;
                    live.verify(&self.adapter, lease.deadline())?;
                    delivery_for::result(self.adapter.press_key_for_window(
                        &info,
                        combo,
                        context.physical_input_policy(),
                        &lease,
                    ))?
                }
                _ => delivery_for::result(crate::ref_action::execute_entry_with_context(
                    &self.adapter,
                    entry,
                    action_for::request(mapped, deadline),
                    &context,
                ))?,
            };
            let started = now();
            let settle_deadline = deadline.capped(Duration::from_secs(5));
            let after = read_window::refresh_or_default(
                &self.adapter,
                live,
                state,
                window,
                settle_deadline,
            )
            .and_then(|model| {
                state.save(file)?;
                Ok(model)
            });
            let ms = u64::try_from(now().saturating_duration_since(started).as_millis())
                .unwrap_or(u64::MAX);
            let mut capped = settle_deadline.is_expired();
            let (delivery, changes, readback) = match after {
                Ok(after) => (
                    delivery,
                    changes(state, before.version, after.version),
                    readback(&after, id, action),
                ),
                Err(error) => {
                    capped |= error.code == RefusalCode::Timeout;
                    let delivery = if capped
                        || matches!(
                            delivery,
                            Delivery::Uncertain { .. } | Delivery::NotDelivered { .. }
                        ) {
                        delivery
                    } else {
                        delivery_for::uncertain(error)
                    };
                    (delivery, unavailable(before.version, before.version), None)
                }
            };
            Ok(ActionOutcome {
                target: id,
                delivery,
                settle: if capped {
                    Settle::Capped { ms }
                } else {
                    Settle::Quiet { ms }
                },
                changes,
                readback,
            })
        })
    }
}

fn changes(state: &LegacyAppState, from: u64, to: u64) -> ChangeSet {
    match state.history.changes_since(from) {
        ChangesSince::Changes(changes) => changes,
        ChangesSince::Gone => unavailable(from, to),
    }
}

fn unavailable(from: u64, to: u64) -> ChangeSet {
    ChangeSet {
        from,
        to,
        records: Vec::new(),
        churn: Vec::new(),
        overflow: true,
    }
}

fn readback(model: &AppModel, id: NodeId, action: &EngineAction) -> Option<Readback> {
    match action {
        EngineAction::Fill { .. } | EngineAction::Type { .. } | EngineAction::Select { .. } => {
            model_walk::control(model, id)?
                .value
                .clone()
                .map(|value| Readback::Value { value })
        }
        EngineAction::Focus => model.focused.map(|id| Readback::Focus { id }),
        _ => None,
    }
}
