use super::{app_state::LegacyAppState, legacy_engine::refusal, locate, model_walk, option_match};
use crate::{
    Action, AppModel, Deadline, Direction, DragParams, EngineAction, EngineError, KeyCombo,
    Modifier, NodeId, PlatformAdapter, Point, PointerButton, RefEntry, RefusalCode, RoleWord,
    ScrollTo,
};

pub(super) fn action(
    adapter: &dyn PlatformAdapter,
    model: &AppModel,
    state: &LegacyAppState,
    id: NodeId,
    request: &EngineAction,
) -> Result<(NodeId, Action), EngineError> {
    let expand_as_check = matches!(request, EngineAction::SetChecked { .. })
        && model_walk::control(model, id)
            .is_some_and(|control| matches!(control.role, RoleWord::Disclosure | RoleWord::Row));
    let mapped = match request {
        EngineAction::Click { count, button } => match (count, button) {
            (1, PointerButton::Left) => Action::Click,
            (2, PointerButton::Left) => Action::DoubleClick,
            (3, PointerButton::Left) => Action::TripleClick,
            (1, PointerButton::Right) => Action::RightClick,
            _ => {
                return Err(unsupported_for(
                    "Click count and button combination is not supported",
                    id,
                    request,
                ));
            }
        },
        EngineAction::Fill { text } => Action::SetValue(text.clone()),
        EngineAction::Type { text } => Action::TypeText(text.clone()),
        EngineAction::Select { option } => {
            let selected = validate_option(model, id, option, request)?;
            Action::Select(selected)
        }
        EngineAction::SetChecked { checked: true } if expand_as_check => Action::Expand,
        EngineAction::SetChecked { checked: false } if expand_as_check => Action::Collapse,
        EngineAction::SetChecked { checked: true } => Action::Check,
        EngineAction::SetChecked { checked: false } => Action::Uncheck,
        EngineAction::Expand { expanded: true } => Action::Expand,
        EngineAction::Expand { expanded: false } => Action::Collapse,
        EngineAction::Press { key, .. } => Action::PressKey(key_combo(adapter, key)?),
        EngineAction::Focus => Action::SetFocus,
        EngineAction::Hover => Action::Hover,
        EngineAction::Scroll {
            to: ScrollTo::Into { id: into },
        } => return Ok((*into, Action::ScrollTo)),
        EngineAction::Scroll {
            to: ScrollTo::Up { amount },
        } => Action::Scroll(Direction::Up, *amount),
        EngineAction::Scroll {
            to: ScrollTo::Down { amount },
        } => Action::Scroll(Direction::Down, *amount),
        EngineAction::Scroll {
            to: ScrollTo::Left { amount },
        } => Action::Scroll(Direction::Left, *amount),
        EngineAction::Scroll {
            to: ScrollTo::Right { amount },
        } => Action::Scroll(Direction::Right, *amount),
        EngineAction::Drag { to } => {
            let end = locate::resolve(model, &state.descriptions, to)?;
            if model_walk::window_of(model, id) != model_walk::window_of(model, end) {
                return Err(unsupported_for(
                    "Cross-window drag requires a fresh drop target",
                    id,
                    request,
                ));
            }
            Action::Drag(DragParams {
                from: drag_point(entry_for(state, id, request)?)
                    .map_err(|error| targeted(error, id, request))?,
                to: drag_point(entry_for(state, end, request)?)
                    .map_err(|error| targeted(error, end, request))?,
                duration_ms: None,
                drop_delay_ms: None,
            })
        }
        EngineAction::SelectText { .. } => {
            return Err(unsupported_for(
                "Selecting text is not supported",
                id,
                request,
            ));
        }
    };
    Ok((id, mapped))
}

fn validate_option(
    model: &AppModel,
    id: NodeId,
    option: &str,
    request: &EngineAction,
) -> Result<String, EngineError> {
    let Some(control) = model_walk::control(model, id) else {
        return Ok(option.to_owned());
    };
    let Some(options) = control.state.options.as_ref() else {
        return Ok(option.to_owned());
    };
    let matches = option_match::matching(options, option);
    if let [selected] = matches.as_slice() {
        return Ok(selected.clone());
    }
    let (code, details) = if matches.is_empty() {
        (
            RefusalCode::OptionUnavailable,
            serde_json::json!({ "option": option, "options": options }),
        )
    } else {
        (
            RefusalCode::OptionAmbiguous,
            serde_json::json!({ "option": option, "matches": matches }),
        )
    };
    let mut error = refusal(
        code,
        "the requested option is not a single available choice",
    );
    error.details = Some(details);
    Err(targeted(error, id, request))
}

pub(super) fn entry(state: &LegacyAppState, id: NodeId) -> Result<&RefEntry, EngineError> {
    if !state.table.knows(id) {
        return Err(locate::stale());
    }
    state
        .entry(id)
        .ok_or_else(|| unsupported("Element is not actionable"))
}

pub(super) fn entry_for<'a>(
    state: &'a LegacyAppState,
    id: NodeId,
    action: &EngineAction,
) -> Result<&'a RefEntry, EngineError> {
    if !state.table.knows(id) {
        return Err(locate::stale());
    }
    state
        .entry(id)
        .ok_or_else(|| unsupported_for("Element is not actionable", id, action))
}

pub(super) fn unsupported(message: &str) -> EngineError {
    refusal(RefusalCode::ActionNotSupported, message)
}

pub(super) fn unsupported_for(message: &str, id: NodeId, action: &EngineAction) -> EngineError {
    targeted(unsupported(message), id, action)
}

pub(super) fn targeted(error: EngineError, id: NodeId, action: &EngineAction) -> EngineError {
    crate::actions::engine_action_operation::with_action_context(error, Some(id), action)
}

fn drag_point(entry: &RefEntry) -> Result<Point, EngineError> {
    if matches!(
        entry.geometry.bounds_space,
        Some(crate::BoundsSpace::Window)
    ) {
        return Err(unsupported("Element screen bounds are unavailable"));
    }
    let bounds = entry
        .geometry
        .bounds
        .filter(|bounds| bounds.width > 0.0 && bounds.height > 0.0)
        .ok_or_else(|| unsupported("Element screen bounds are unavailable"))?
        .validate()?;
    let point = Point {
        x: bounds.x + bounds.width / 2.0,
        y: bounds.y + bounds.height / 2.0,
    };
    point.validate()?;
    Ok(point)
}

pub(super) fn key_combo(adapter: &dyn PlatformAdapter, raw: &str) -> Result<KeyCombo, EngineError> {
    let invalid = |message| refusal(RefusalCode::InvalidArgs, message);
    let compact = raw.replace(' ', "");
    let lower = compact.to_lowercase();
    let mut parts = lower.rsplit('+');
    let key = parts
        .next()
        .filter(|key| !key.is_empty())
        .ok_or_else(|| invalid("Empty key combo"))?;
    let mut modifiers = Vec::new();
    for part in parts {
        modifiers.push(match part {
            "meta" | "cmd" | "command" | "super" | "win" => Modifier::Meta,
            "ctrl" | "control" => Modifier::Ctrl,
            "alt" | "option" => Modifier::Alt,
            "shift" => Modifier::Shift,
            _ => return Err(invalid("Unknown key modifier")),
        });
    }
    modifiers.reverse();
    if compact.len() == 1 && compact.as_bytes()[0].is_ascii_uppercase() {
        modifiers.push(Modifier::Shift);
    }
    let combo = KeyCombo {
        key: key.to_owned(),
        modifiers,
    };
    if adapter.is_blocked_combo(&combo) {
        Err(refusal(RefusalCode::PolicyDenied, "Key combo is blocked"))
    } else {
        Ok(combo)
    }
}

pub(super) fn request(
    context: &crate::CommandContext,
    action: Action,
    deadline: Deadline,
) -> crate::ActionRequest {
    context
        .request_base(action)
        .with_timeout_ms(Some(deadline.remaining_ms()))
}
