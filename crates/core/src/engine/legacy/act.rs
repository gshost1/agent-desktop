use super::{
    act_target, action_for, action_settle::ActionSettle, degraded_inventory, delivery_for,
    legacy_engine::LegacyEngine, live_app::LiveApp, locate, model_walk, press, read_window_refresh,
    scroll_target, window_inventory,
};
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use crate::wait::deadline::enter_scope;
use std::time::Duration;

use crate::{
    Action, ActionOutcome, ActionRequest, ActionResult, AdapterError, AppId, AppModel,
    CommandContext, Deadline, Delivery, DeliverySemantics, EngineAction, EngineError,
    EngineLocator, NodeId, PlatformAdapter, PointerButton, Readback, RefusalCode,
    SCROLL_ACTION_UNAVAILABLE_KIND, ScrollTo, Target,
};

const LOCATE_READ_CAP: Duration = Duration::from_secs(6);
const DELIVERY_RESERVE_CAP: Duration = Duration::from_millis(1_500);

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
        let mut input_sent = false;
        self.with_state(app, deadline, |live, state, file| {
            let locate_deadline = action_locate_deadline(deadline);
            let (before, focused_window) = if menu.is_some() {
                read_window_refresh::refresh_with_focus(&self.adapter, live, state, None, locate_deadline)?
            } else {
                (
                    act_target::refresh_target(
                        &self.adapter,
                        live,
                        state,
                        act_target::TargetRefresh {
                            target,
                            action,
                            deadline: locate_deadline,
                        },
                    )?,
                    None,
                )
            };
            state.save(file)?;
            let _scope = enter_scope(Some(deadline));
            let delivery_deadline = action_delivery_deadline(deadline);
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
                live.verify(&self.adapter, delivery_deadline)?;
                let delivery = delivery_for::result(
                    &live.info.name,
                    self.adapter.press_menu_path(&request, delivery_deadline),
                )?;
                (id, None, delivery)
            } else if let EngineAction::Press { key, in_target } = action
                && (!in_target
                    || matches!(target, Target::Id { id } if state.window_id(*id).is_some()))
            {
                let id = act_target::resolve(&self.adapter, &before, state, target, action)?;
                let window = act_target::window_of(&before, state, id);
                let combo = action_for::key_combo(&self.adapter, key)?;
                let lease = press::prepare(&self.adapter, live, delivery_deadline)?;
                let focused = if *in_target {
                    None
                } else {
                    press::focused_window(&self.adapter, live, &mut state.table, lease.deadline())?
                };
                let adapter_window = window
                    .filter(|_| *in_target)
                    .map(|id| state.window_id(id).ok_or_else(locate::stale))
                    .transpose()?;
                let delivery = press::deliver(&self.adapter, live, adapter_window, &combo, &lease)?;
                let settle_window = focused.or(window);
                let target = if *in_target {
                    id
                } else {
                    settle_window.unwrap_or(id)
                };
                (target, settle_window, delivery)
            } else {
                let id = act_target::resolve(&self.adapter, &before, state, target, action)?;
                let window_scroll = state.window_id(id).is_some()
                    && matches!(action, EngineAction::Scroll { to } if !matches!(to, ScrollTo::Into { .. }));
                let block_target = matches!(target, Target::Block { .. });
                let dispatch = if window_scroll {
                    scroll_target::main_area(&before, state, id)?
                } else if block_target {
                    act_target::block_dispatch(&before, state, id, action)?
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
                        .resolve_element_strict(entry, delivery_deadline)
                        .map_err(|error| delivery_for::adapter_refusal(&live.info.name, error))?;
                    let request = SelectTextRequest {
                        text: text.clone(),
                        before: prefix.clone(),
                        after: suffix.clone(),
                    };
                    live.verify(&self.adapter, delivery_deadline)?;
                    let delivery = delivery_for::result(
                        &live.info.name,
                        self.adapter.select_text(&handle, &request, delivery_deadline),
                    )?;
                    (act_target::window_of(&before, state, id), delivery)
                } else {
                    action_for::entry(state, dispatch)?;
                    let (dispatch_id, mapped) =
                        action_for::action(&self.adapter, &before, state, dispatch, action)?;
                    let entry = action_for::entry(state, dispatch_id)?;
                    let window = act_target::window_of(&before, state, dispatch_id);
                    live.verify(&self.adapter, delivery_deadline)?;
                    let mapped_is_scroll = matches!(mapped, Action::Scroll(..));
                    let scroll = (block_target || window_scroll) && mapped_is_scroll;
                    let context = CommandContext::default().with_headed(self.pointer_input);
                    let request = action_for::request(&context, mapped, delivery_deadline);
                    let delivery = if scroll {
                        let (delivery, position) = scroll_block(
                            &self.adapter,
                            live,
                            scroll_target::ScrollDispatch {
                                entry,
                                window: window_scroll,
                            },
                            request,
                            delivery_deadline,
                        )?;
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
                            delivery_for::result(&live.info.name, result)?
                        }
                    };
                    (window, delivery)
                };
                (id, window, delivery)
            };
            input_sent = true;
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
            let readback = after
                .as_ref()
                .filter(|model| !degraded_inventory::cg_truncated(model))
                .and_then(|after| readback(after, id, action));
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
                target: id,
                delivery,
                settle,
                changes,
                readback,
            })
        })
        .map_err(|error| deadline_before_send(error, input_sent))
    }
}

fn deadline_before_send(error: EngineError, input_sent: bool) -> EngineError {
    if input_sent || error.code != RefusalCode::Timeout {
        return error;
    }
    EngineError {
        code: RefusalCode::DeadlineBeforeSend,
        ..error
    }
}

fn action_locate_deadline(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    deadline.capped((remaining / 2).min(LOCATE_READ_CAP))
}

fn action_delivery_deadline(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    let reserve = DELIVERY_RESERVE_CAP.min(remaining / 3);
    deadline.capped(remaining.saturating_sub(reserve))
}

fn scroll_block(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    target: scroll_target::ScrollDispatch<'_>,
    request: ActionRequest,
    deadline: Deadline,
) -> Result<(Delivery, Option<ScrollPosition>), EngineError> {
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)?;
    live.verify(adapter, lease.deadline())?;
    let handle = adapter
        .resolve_element_strict(target.entry, lease.deadline())
        .map_err(|error| delivery_for::adapter_refusal(&live.info.name, error))?;
    lease.deadline().ensure_remaining()?;
    let request = request.with_timeout_ms(Some(lease.deadline().remaining_ms()));
    let result = if target.window {
        adapter.execute_window_scroll(&handle, request, &lease)
    } else {
        adapter.execute_action(&handle, request, &lease)
    };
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
#[path = "act_deadline_tests.rs"]
mod deadline_tests;

#[cfg(test)]
#[path = "act_truncated_tests.rs"]
mod truncated_tests;

#[cfg(test)]
#[path = "act_drag_tests.rs"]
mod drag_tests;

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "act_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[path = "act_secure_tests.rs"]
mod secure_tests;

#[cfg(test)]
#[path = "act_scroll_tests.rs"]
mod scroll_tests;
