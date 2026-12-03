use super::{
    act_readback::readback, act_scroll, act_target, action_for, action_settle::ActionSettle,
    degraded_inventory, delivery_for, legacy_engine::LegacyEngine, locate, menu_path_error, press,
    read_window_refresh, scroll_target, window_inventory,
};
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::tree::state::{SECURE, has_state};
use crate::wait::deadline::enter_scope;
use std::time::Duration;

use crate::{
    Action, ActionOutcome, AppId, CommandContext, Deadline, Delivery, EngineAction, EngineError,
    EngineLocator, PlatformAdapter, PointerButton, Readback, RefusalCode, ScrollTo, Target,
};

const LOCATE_READ_CAP: Duration = Duration::from_secs(10);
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
            let locate_read = if menu.is_some() {
                read_window_refresh::refresh_with_focus(&self.adapter, live, state, None, locate_deadline)?
            } else {
                act_target::refresh_target(
                    &self.adapter,
                    live,
                    state,
                    act_target::TargetRefresh {
                        target,
                        action,
                        deadline: locate_deadline,
                    },
                )?
            };
            let focused_window = locate_read.focused;
            let committed_locate = locate_read.committed;
            let before = locate_read.model;
            let committed_before = if committed_locate {
                Some(before.clone())
            } else {
                state.history.latest().cloned()
            };
            state.save(file)?;
            let _scope = enter_scope(Some(deadline));
            let delivery_deadline = action_delivery_deadline(deadline);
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
                live.verify(&self.adapter, delivery_deadline)?;
                let delivery = delivery_for::result(
                    &live.info.name,
                    self.adapter
                        .press_menu_path(&request, delivery_deadline)
                        .map_err(|error| menu_path_error::normalize(&request, error)),
                )?;
                (id, None, delivery)
            } else if let EngineAction::Press { key, in_target } = action
                && (!in_target
                    || matches!(target, Target::Id { id } if state.window_id(*id).is_some()))
            {
                let id = act_target::resolve(&self.adapter, &before, state, target, action)?;
                let window = act_target::window_of(&before, state, id);
                let combo = action_for::key_combo(&self.adapter, key)?;
                let lease = press::prepare(&self.adapter, live, delivery_deadline)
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
                    _ => act_target::resolve(&self.adapter, &before, state, target, action)?,
                };
                let EngineAction::Type { text } = action else {
                    return Err(action_for::unsupported_for(
                        "Type text is unavailable",
                        id,
                        action,
                    ));
                };
                let lease = press::prepare(&self.adapter, live, delivery_deadline)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                let delivery = press::deliver_text(&self.adapter, live, text, &lease)
                    .map_err(|error| action_for::targeted(error, id, action))?;
                (id, Some(id), delivery)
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
                        .resolve_element_strict(entry, delivery_deadline)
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
                    live.verify(&self.adapter, delivery_deadline)?;
                    let delivery = delivery_for::result(
                        &live.info.name,
                        self.adapter.select_text(&handle, &request, delivery_deadline),
                    )
                    .map_err(|error| action_for::targeted(error, id, action))?;
                    (act_target::window_of(&before, state, id), delivery)
                } else {
                    action_for::entry_for(state, dispatch, action)?;
                    let (dispatch_id, mapped) =
                        action_for::action(&self.adapter, &before, state, dispatch, action)?;
                    let entry = action_for::entry_for(state, dispatch_id, action)?;
                    let window = act_target::window_of(&before, state, dispatch_id);
                    live.verify(&self.adapter, delivery_deadline)?;
                    let mapped_is_scroll = matches!(mapped, Action::Scroll(..));
                    let scroll = (block_target || window_scroll) && mapped_is_scroll;
                    let context = CommandContext::default().with_headed(self.pointer_input);
                    let request = action_for::request(&context, mapped, delivery_deadline);
                    let delivery = if scroll {
                        let (delivery, position) = act_scroll::scroll_block(
                            &self.adapter,
                            live,
                            scroll_target::ScrollDispatch {
                                entry,
                                window: window_scroll,
                            },
                            request,
                            delivery_deadline,
                        )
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
                            let (delivery, position) = act_scroll::scroll_delivery(&live.info.name, result)?;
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
                    committed_before: committed_before.as_ref(),
                    locate_before: &before,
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
                EngineAction::Scroll { .. } => scroll_position.and_then(act_scroll::scroll_readback),
                _ => readback,
            };
            Ok(ActionOutcome {
                target: outcome_target,
                delivery,
                settle,
                changes,
                model: after,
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
    deadline.capped((remaining * 2 / 3).min(LOCATE_READ_CAP))
}

fn action_delivery_deadline(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    let reserve = DELIVERY_RESERVE_CAP.min(remaining / 3);
    deadline.capped(remaining.saturating_sub(reserve))
}

#[cfg(test)]
#[path = "act_deadline_tests.rs"]
mod deadline_tests;

#[cfg(test)]
#[path = "act_truncated_tests.rs"]
mod truncated_tests;

#[cfg(test)]
#[path = "act_scan_tests.rs"]
mod scan_tests;

#[cfg(test)]
#[path = "act_lineage_tests.rs"]
mod lineage_tests;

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
#[path = "act_select_tests.rs"]
mod select_tests;

#[cfg(test)]
#[path = "act_scroll_tests.rs"]
mod scroll_tests;
