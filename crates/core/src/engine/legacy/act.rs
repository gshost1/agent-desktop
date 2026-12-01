use super::{
    action_for, app_state::LegacyAppState, delivery_for, legacy_engine::LegacyEngine,
    live_app::LiveApp, locate, model_walk, read_window, window_inventory,
};
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::wait::deadline::{enter_scope, now};
use crate::{
    Action, ActionOutcome, AppId, AppModel, ChangeSet, ChangesSince, CommandContext, Deadline,
    Delivery, EngineAction, EngineError, EngineLocator, KeyCombo, NodeId, PlatformAdapter,
    PointerButton, Readback, RefusalCode, ScrollTo, Settle, Target,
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
        let menu = match target {
            Target::Locate {
                locator: EngineLocator::MenuPath { segments },
            } => {
                if !matches!(
                    action,
                    EngineAction::Click {
                        count: 1,
                        button: PointerButton::Left,
                    }
                ) {
                    return Err(action_for::unsupported(
                        "Menu paths require a single left click",
                    ));
                }
                Some(segments)
            }
            _ => None,
        };
        self.with_state(app, deadline, |live, state, file| {
            let (before, focused_window) = if menu.is_some() {
                read_window::refresh_with_focus(&self.adapter, live, state, None, deadline)?
            } else {
                (
                    refresh_target(&self.adapter, live, state, target, deadline)?,
                    None,
                )
            };
            state.save(file)?;
            let _scope = enter_scope(Some(deadline));
            let (id, window, delivery) = if let Some(segments) = menu {
                let id = before
                    .menubar
                    .as_ref()
                    .map(|bar| bar.id)
                    .or(focused_window)
                    .ok_or_else(window_inventory::missing_window)?;
                let request = MenuPathRequest {
                    pid: live.info.pid,
                    segments: segments.clone(),
                };
                live.verify(&self.adapter, deadline)?;
                let delivery =
                    delivery_for::result(self.adapter.press_menu_path(&request, deadline))?;
                (id, None, delivery)
            } else {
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
                }
                let (window, delivery) = if let EngineAction::SelectText {
                    text,
                    before: prefix,
                    after: suffix,
                } = action
                {
                    let entry = action_for::entry(state, id)?;
                    let handle = self
                        .adapter
                        .resolve_element_strict(entry, deadline)
                        .map_err(delivery_for::adapter_refusal)?;
                    let request = SelectTextRequest {
                        text: text.clone(),
                        before: prefix.clone(),
                        after: suffix.clone(),
                    };
                    live.verify(&self.adapter, deadline)?;
                    let delivery = delivery_for::result(
                        self.adapter.select_text(&handle, &request, deadline),
                    )?;
                    (model_walk::window_of(&before, id), delivery)
                } else {
                    if !matches!(target, Target::Block { .. }) {
                        action_for::entry(state, id)?;
                    }
                    let (dispatch_id, mapped) =
                        action_for::action(&self.adapter, &before, state, id, action)?;
                    let entry = action_for::entry(state, dispatch_id)?;
                    let window = model_walk::window_of(&before, dispatch_id);
                    let adapter_window = window.and_then(|id| state.window_id(id));
                    live.verify(&self.adapter, deadline)?;
                    let delivery = match (action, &mapped) {
                        (
                            EngineAction::Press {
                                in_target: false, ..
                            },
                            Action::PressKey(combo),
                        ) => {
                            press_window_key(&self.adapter, live, adapter_window, combo, deadline)?
                        }
                        _ => delivery_for::result(crate::ref_action::execute_entry_with_context(
                            &self.adapter,
                            entry,
                            action_for::request(mapped, deadline),
                            &CommandContext::default(),
                        ))?,
                    };
                    (window, delivery)
                };
                (id, window, delivery)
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
            let readback = match action {
                EngineAction::SelectText { text, .. }
                    if matches!(delivery, Delivery::Verified { .. }) =>
                {
                    Some(Readback::Value {
                        value: text.clone(),
                    })
                }
                _ => readback,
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

fn refresh_target(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    target: &Target,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match target {
        Target::Id { id } => {
            action_for::entry(state, *id)?;
            let window = state
                .history
                .latest()
                .and_then(|model| model_walk::window_of(model, *id));
            read_window::refresh(adapter, live, state, window, deadline)
        }
        Target::Locate { locator } => {
            read_window::refresh_locator(adapter, live, state, locator, deadline)
        }
        Target::Block { .. } => {
            let window = state
                .history
                .latest()
                .and_then(|model| locate::window_hint(model, &state.descriptions, target));
            read_window::refresh_or_default(adapter, live, state, window, deadline)
        }
    }
}

fn press_window_key(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    window: Option<&str>,
    combo: &KeyCombo,
    deadline: Deadline,
) -> Result<Delivery, EngineError> {
    let info = window_inventory::list(adapter, &live.info, deadline)?
        .into_iter()
        .find(|info| Some(info.id.as_str()) == window)
        .ok_or_else(window_inventory::missing_window)?;
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)
        .map_err(crate::AdapterError::unsent)?;
    adapter
        .prepare_keyboard_input()
        .map_err(crate::AdapterError::unsent)?;
    live.verify(adapter, lease.deadline())?;
    delivery_for::result(adapter.press_key_for_window(
        &info,
        combo,
        CommandContext::default().physical_input_policy(),
        &lease,
    ))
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

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;
