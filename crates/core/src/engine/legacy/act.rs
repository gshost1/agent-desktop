use super::{
    act_readback::readback, act_type, action_for, action_settle::ActionSettle,
    app_state::LegacyAppState, degraded_inventory, delivery_for, legacy_engine::LegacyEngine,
    live_app::LiveApp, locate, menu_path_error, model_walk, press, read_window, scroll_target,
    window_inventory,
};
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::tree::state::{SECURE, has_state};
use crate::wait::deadline::enter_scope;
use crate::{
    Action, ActionOutcome, ActionRequest, ActionResult, AdapterError, AppId, AppModel,
    CommandContext, Deadline, Delivery, DeliverySemantics, EngineAction, EngineError,
    EngineLocator, NodeId, PlatformAdapter, PointerButton, Readback,
    SCROLL_ACTION_UNAVAILABLE_KIND, ScrollTo, Target,
};

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn act_on(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        deadline: Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        if !self.pointer_input {
            match action {
                EngineAction::Hover => return Err(delivery_for::pointer_required("hover")),
                EngineAction::Drag { .. } => return Err(delivery_for::pointer_required("drag")),
                _ => {}
            }
        }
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
                    act_type::refresh_target(&self.adapter, live, state, target, deadline)?,
                    None,
                )
            };
            state.save(file)?;
            let _scope = enter_scope(Some(deadline));
            let type_at_window = matches!(action, EngineAction::Type { .. })
                && matches!(target, Target::Id { id } if state.window_id(*id).is_some());
            let mut scroll_position = None;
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
                let delivery = delivery_for::result(
                    &live.info.name,
                    self.adapter
                        .press_menu_path(&request, deadline)
                        .map_err(|error| menu_path_error::normalize(&request, error)),
                )?;
                (id, None, delivery)
            } else if let EngineAction::Press { key, in_target } = action
                && (!in_target
                    || matches!(target, Target::Id { id } if state.window_id(*id).is_some()))
            {
                let id = locate::resolve(&before, &state.descriptions, target)?;
                let window = model_walk::window_of(&before, id);
                let combo = action_for::key_combo(&self.adapter, key)?;
                let lease = press::prepare(&self.adapter, live, deadline)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                let focused = if *in_target {
                    None
                } else {
                    press::focused_window(&self.adapter, live, &mut state.table, lease.deadline())
                        .map_err(|error| action_for::targeted(error, id, action))?
                };
                let adapter_window = window
                    .filter(|_| *in_target)
                    .map(|id| state.window_id(id).ok_or_else(locate::stale))
                    .transpose()?;
                let delivery = press::deliver(&self.adapter, live, adapter_window, &combo, &lease)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                let settle_window = focused.or(window);
                let target = if *in_target {
                    id
                } else {
                    settle_window.unwrap_or(id)
                };
                (target, settle_window, delivery)
            } else if type_at_window {
                let id = match target {
                    Target::Id { id }
                        if before.windows.iter().any(|window| window.id == *id) =>
                    {
                        *id
                    }
                    _ => locate::resolve(&before, &state.descriptions, target)?,
                };
                let EngineAction::Type { text } = action else {
                    return Err(action_for::unsupported("Type text is unavailable"));
                };
                let lease = press::prepare(&self.adapter, live, deadline)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                let delivery = press::deliver_text(&self.adapter, live, text, &lease)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                (id, Some(id), delivery)
            } else {
                let id = locate::resolve(&before, &state.descriptions, target)?;
                let window_scroll = state.window_id(id).is_some()
                    && matches!(action, EngineAction::Scroll { to } if !matches!(to, ScrollTo::Into { .. }));
                let block_target = matches!(target, Target::Block { .. });
                let dispatch = if window_scroll {
                    scroll_target::main_area(&before, state, id)?
                } else if block_target {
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
                    let entry = action_for::entry_for(state, id, action)?;
                    if has_state(&entry.capabilities.states, SECURE) {
                        return Err(action_for::unsupported_for(
                            "Text selection is unavailable for secure fields",
                            id,
                            action,
                        ));
                    }
                    let handle = self
                        .adapter
                        .resolve_element_strict(entry, deadline)
                        .map_err(|error| {
                            action_for::targeted(
                                delivery_for::adapter_refusal(&live.info.name, error),
                                id,
                                action,
                            )
                        })?;
                    let request = SelectTextRequest {
                        text: text.clone(),
                        before: prefix.clone(),
                        after: suffix.clone(),
                    };
                    live.verify(&self.adapter, deadline)?;
                    let delivery = delivery_for::result(
                        &live.info.name,
                        self.adapter.select_text(&handle, &request, deadline),
                    )
                    .map_err(|error| action_for::targeted(error, id, action))?;
                    (model_walk::window_of(&before, id), delivery)
                } else {
                    action_for::entry_for(state, dispatch, action)?;
                    let (dispatch_id, mapped) =
                        action_for::action(&self.adapter, &before, state, dispatch, action)?;
                    let entry = action_for::entry_for(state, dispatch_id, action)?;
                    let window = model_walk::window_of(&before, dispatch_id);
                    live.verify(&self.adapter, deadline)?;
                    let mapped_is_scroll = matches!(mapped, Action::Scroll(..));
                    let scroll = (block_target || window_scroll) && mapped_is_scroll;
                    let context = CommandContext::default().with_headed(self.pointer_input);
                    let request = action_for::request(&context, mapped, deadline);
                    let delivery = if scroll {
                        let (delivery, position) =
                            scroll_block(&self.adapter, live, entry, request, deadline)
                                .map_err(|error| action_for::targeted(error, dispatch_id, action))?;
                        scroll_position = position;
                        delivery
                    } else {
                        let result = crate::ref_action::execute_entry_with_context(
                            &self.adapter,
                            entry,
                            request,
                            &context,
                        );
                        if !self.pointer_input
                            && let Some(refusal) = result
                                .as_ref()
                                .err()
                                .and_then(|error| delivery_for::pointer_policy_refusal(action, error))
                        {
                            return Err(refusal);
                        }
                        if mapped_is_scroll {
                            let (delivery, position) = scroll_delivery(&live.info.name, result)?;
                            scroll_position = position;
                            delivery
                        } else {
                            delivery_for::result(&live.info.name, result)
                                .map_err(|error| action_for::targeted(error, dispatch_id, action))?
                        }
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
            let outcome_target = if type_at_window {
                after.as_ref().and_then(|model| model.focused).unwrap_or(id)
            } else {
                id
            };
            let readback = after
                .as_ref()
                .filter(|model| !degraded_inventory::cg_truncated(model))
                .and_then(|after| readback(after, outcome_target, action));
            let readback = match action {
                EngineAction::SelectText { text, .. }
                    if matches!(delivery, Delivery::Verified { .. }) =>
                {
                    Some(Readback::Value {
                        value: text.clone(),
                    })
                }
                EngineAction::Scroll { .. } => scroll_position.and_then(scroll_readback),
                _ => readback,
            };
            Ok(ActionOutcome {
                target: outcome_target,
                delivery,
                settle,
                changes,
                readback,
            })
        })
    }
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
                Err(action_for::unsupported_for(
                    "Scroll destination is outside the target block",
                    id,
                    action,
                ))
            }
        }
        EngineAction::Scroll { .. } if state.entry(id).is_some() => Ok(id),
        EngineAction::Scroll { .. } => {
            let mut first = None;
            model_walk::visit(model, |_, path, node| {
                if first.is_none() && path.contains(&id) && state.entry(node.id()).is_some() {
                    first = Some(node.id());
                }
            });
            first.ok_or_else(|| {
                action_for::unsupported_for(
                    "Scrollable block has no actionable descendant",
                    id,
                    action,
                )
            })
        }
        _ => Err(action_for::unsupported_for(
            "Action requires an actionable element",
            id,
            action,
        )),
    }
}

fn scroll_block(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    entry: &crate::RefEntry,
    request: ActionRequest,
    deadline: Deadline,
) -> Result<(Delivery, Option<ScrollPosition>), EngineError> {
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)?;
    live.verify(adapter, lease.deadline())?;
    let handle = adapter
        .resolve_element_strict(entry, lease.deadline())
        .map_err(|error| delivery_for::adapter_refusal(&live.info.name, error))?;
    lease.deadline().ensure_remaining()?;
    let result = adapter.execute_action(
        &handle,
        request.with_timeout_ms(Some(lease.deadline().remaining_ms())),
        &lease,
    );
    scroll_delivery(&live.info.name, result)
}

/// A scroll's delivery and position. A page scroll the area refused because it already sits at its end is no
/// failure for the caller: nothing was sent, and the readback says the end is reached.
fn scroll_delivery(
    app: &str,
    result: Result<ActionResult, AdapterError>,
) -> Result<(Delivery, Option<ScrollPosition>), EngineError> {
    if let Err(error) = &result
        && error.disposition == DeliverySemantics::NotDelivered
        && error
            .details
            .as_ref()
            .is_some_and(|details| details["kind"] == SCROLL_ACTION_UNAVAILABLE_KIND)
    {
        return Ok((
            Delivery::NotDelivered {
                signal: "scroll_area_at_end".into(),
            },
            Some((Some(false), Some(true))),
        ));
    }
    let position = result.as_ref().ok().and_then(ActionResult::scroll_position);
    Ok((delivery_for::result(app, result)?, position))
}

type ScrollPosition = (Option<bool>, Option<bool>);

/// What a scroll showed: an area that did not move is taken to be at its end unless the platform said otherwise,
/// and an area whose movement is unknown reports only a known end.
fn scroll_readback((moved, at_end): ScrollPosition) -> Option<Readback> {
    match (moved, at_end) {
        (Some(moved), at_end) => Some(Readback::Scroll {
            moved,
            at_end: at_end.unwrap_or(!moved),
        }),
        (None, Some(true)) => Some(Readback::Scroll {
            moved: false,
            at_end: true,
        }),
        (None, _) => None,
    }
}

#[cfg(test)]
#[path = "act_review_tests.rs"]
mod review_tests;
#[cfg(test)]
#[path = "act_scroll_tests.rs"]
mod scroll_tests;
#[cfg(test)]
#[path = "act_secure_tests.rs"]
mod secure_tests;
#[cfg(test)]
#[path = "act_select_tests.rs"]
mod select_tests;
#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;
