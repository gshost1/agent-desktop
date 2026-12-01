use super::{
    action_for, action_settle::ActionSettle, app_state::LegacyAppState, delivery_for,
    legacy_engine::LegacyEngine, live_app::LiveApp, locate, model_walk, read_window,
    window_inventory,
};
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use crate::wait::deadline::enter_scope;
use crate::{
    Action, ActionOutcome, AppId, AppModel, CommandContext, Deadline, Delivery, EngineAction,
    EngineError, EngineLocator, KeyCombo, NodeId, PlatformAdapter, PointerButton, Readback,
    RefusalCode, ScrollTo, Target,
};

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
            } else if let EngineAction::Press {
                key,
                in_target: false,
            } = action
            {
                let id = locate::resolve(&before, &state.descriptions, target)?;
                let window = model_walk::window_of(&before, id);
                let adapter_window = window.and_then(|id| state.window_id(id));
                let combo = action_for::key_combo(&self.adapter, key)?;
                let delivery =
                    press_window_key(&self.adapter, live, adapter_window, &combo, deadline)?;
                (id, window, delivery)
            } else {
                let id = locate::resolve(&before, &state.descriptions, target)?;
                let dispatch = if matches!(target, Target::Block { .. }) {
                    block_dispatch(&before, state, id, action)?
                } else {
                    id
                };
                let (window, delivery) = if let EngineAction::SelectText {
                    text,
                    before: prefix,
                    after: suffix,
                } = action
                {
                    let entry = action_for::entry(state, id)?;
                    if has_state(&entry.capabilities.states, SECURE) {
                        return Err(action_for::unsupported(
                            "Text selection is unavailable for secure fields",
                        ));
                    }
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
                    action_for::entry(state, dispatch)?;
                    let (dispatch_id, mapped) =
                        action_for::action(&self.adapter, &before, state, dispatch, action)?;
                    let entry = action_for::entry(state, dispatch_id)?;
                    let window = model_walk::window_of(&before, dispatch_id);
                    live.verify(&self.adapter, deadline)?;
                    let delivery = if matches!(target, Target::Block { .. })
                        && matches!(mapped, Action::Scroll(..))
                    {
                        scroll_block(&self.adapter, live, entry, mapped, deadline)?
                    } else {
                        delivery_for::result(crate::ref_action::execute_entry_with_context(
                            &self.adapter,
                            entry,
                            action_for::request(mapped, deadline),
                            &CommandContext::default(),
                        ))?
                    };
                    (window, delivery)
                };
                (id, window, delivery)
            };
            let verified = matches!(
                delivery,
                Delivery::Verified { .. } | Delivery::NotDelivered { .. }
            );
            let (settle, changes, after) = self.settle_action(
                live,
                state,
                file,
                ActionSettle {
                    before: &before,
                    window,
                    target: id,
                    deadline,
                    verified,
                },
            );
            let readback = after.as_ref().and_then(|after| readback(after, id, action));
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
                settle,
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
            if !state.table.knows(*id) {
                return Err(locate::stale());
            }
            let window = if state.window_id(*id).is_some() {
                Some(*id)
            } else {
                state
                    .history
                    .latest()
                    .and_then(|model| model_walk::window_of(model, *id))
            };
            read_window::refresh(adapter, live, state, window, deadline).map_err(|error| {
                if error.code == RefusalCode::WindowNotFound {
                    locate::stale()
                } else {
                    error
                }
            })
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
        .find(|info| window.map_or(info.state.is_focused, |id| info.id == id))
        .ok_or_else(|| match window {
            Some(_) => locate::stale(),
            None => window_inventory::missing_window(),
        })?;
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

fn block_dispatch(
    model: &AppModel,
    state: &LegacyAppState,
    id: NodeId,
    action: &EngineAction,
) -> Result<NodeId, EngineError> {
    match action {
        EngineAction::Scroll {
            to: ScrollTo::Into { id: child },
        } => {
            if model_walk::inside(model, id, *child) {
                Ok(*child)
            } else {
                Err(action_for::unsupported(
                    "Scroll destination is outside the target block",
                ))
            }
        }
        EngineAction::Scroll { .. } => {
            let mut first = None;
            model_walk::visit(model, |_, path, node| {
                if first.is_none() && path.contains(&id) && state.entry(node.id()).is_some() {
                    first = Some(node.id());
                }
            });
            first.ok_or_else(|| {
                action_for::unsupported("Scrollable block has no actionable descendant")
            })
        }
        _ => Err(action_for::unsupported(
            "Action requires an actionable element",
        )),
    }
}

fn scroll_block(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    entry: &crate::RefEntry,
    action: Action,
    deadline: Deadline,
) -> Result<Delivery, EngineError> {
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)?;
    live.verify(adapter, lease.deadline())?;
    let handle = adapter
        .resolve_element_strict(entry, lease.deadline())
        .map_err(delivery_for::adapter_refusal)?;
    lease.deadline().ensure_remaining()?;
    delivery_for::result(adapter.execute_action(
        &handle,
        action_for::request(action, lease.deadline()),
        &lease,
    ))
}

fn readback(model: &AppModel, id: NodeId, action: &EngineAction) -> Option<Readback> {
    match action {
        EngineAction::Fill { .. } | EngineAction::Type { .. } | EngineAction::Select { .. } => {
            let control = model_walk::control(model, id)?;
            let value = control.value.as_deref()?;
            let value = if has_state(&control.state.states, SECURE) {
                if value.trim().is_empty() {
                    return None;
                }
                SECURE_VALUE_MASK
            } else {
                value
            };
            Some(Readback::Value {
                value: value.to_owned(),
            })
        }
        EngineAction::Focus => model.focused.map(|id| Readback::Focus { id }),
        _ => None,
    }
}

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "act_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[path = "act_secure_tests.rs"]
mod secure_tests;
