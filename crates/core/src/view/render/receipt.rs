use std::fmt::Write;

use super::literal;
use crate::{ActionOutcome, Control, Delivery, EngineAction, PointerButton, Readback, ScrollTo};

pub(super) fn render(
    action: &EngineAction,
    outcome: &ActionOutcome,
    control: Option<&Control>,
    token: &str,
    implicit_type: bool,
) -> String {
    let mut receipt = match action {
        EngineAction::Click {
            button: PointerButton::Right,
            ..
        } => target("right-click", token),
        EngineAction::Click { count: 2, .. } => target("double-click", token),
        EngineAction::Click { .. } => target("click", token),
        EngineAction::Fill { .. } => target("fill", token),
        EngineAction::Type { .. } if implicit_type && !token.is_empty() => target("type in", token),
        EngineAction::Type { .. } => target("type", token),
        EngineAction::Select { .. } => target("select", token),
        EngineAction::Expand { expanded: true } | EngineAction::SetChecked { checked: true } => {
            target("check", token)
        }
        EngineAction::Expand { expanded: false } | EngineAction::SetChecked { checked: false } => {
            target("uncheck", token)
        }
        EngineAction::Press { key, in_target } => {
            let key = match key.to_ascii_lowercase().as_str() {
                "return" | "enter" => "Enter",
                "escape" | "esc" => "Escape",
                "tab" => "Tab",
                "space" => "Space",
                _ => key,
            };
            let lead = format!("press {}", literal::brackets(key));
            if *in_target && !token.is_empty() {
                format!("{lead} in {token}")
            } else {
                lead
            }
        }
        EngineAction::Scroll { to } => match to {
            ScrollTo::Up { .. } => "scroll up".into(),
            ScrollTo::Down { .. } => "scroll down".into(),
            ScrollTo::Left { .. } => "scroll left".into(),
            ScrollTo::Right { .. } => "scroll right".into(),
            ScrollTo::Into { .. } => target("scroll", token),
        },
        EngineAction::Focus => target("focus", token),
        EngineAction::Hover => target("hover", token),
        EngineAction::Drag { .. } => target("drag", token),
        EngineAction::SelectText { .. } => target("select text", token),
    };
    if let Delivery::Uncertain { code, .. } = outcome.delivery {
        let code = serde_json::to_value(code).ok();
        let code = code
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .unwrap_or("internal");
        return format!("sent {receipt}, result unknown ({code}): deskref snap before you retry");
    }
    if let Some(Readback::Scroll { moved, at_end }) = outcome.readback {
        receipt.push_str(match (moved, at_end) {
            (true, true) => ": at end",
            (false, true) => ": did not move, at end",
            (false, false) => ": did not move",
            (true, false) => "",
        });
    }
    if matches!(action, EngineAction::Focus)
        && !matches!(outcome.readback, Some(Readback::Focus { id }) if id == outcome.target)
    {
        receipt.push_str("; focus did not stay");
    }
    if let Some(control) = control
        && !control.state.states.iter().any(|state| state == "secure")
        && let Some(Readback::Value { value }) = &outcome.readback
    {
        let asked = match action {
            EngineAction::Fill { text } if value != text => Some(text),
            EngineAction::Type { text } if !value.ends_with(text) => Some(text),
            _ => None,
        };
        if let Some(asked) = asked {
            let _ = write!(receipt, "; asked {}", value_literal(asked));
        }
    }
    if matches!(outcome.delivery, Delivery::NotDelivered { .. }) {
        receipt.push_str("; already so");
    }
    format!("ok {receipt}")
}

fn target(verb: &str, token: &str) -> String {
    if token.is_empty() {
        verb.to_owned()
    } else {
        format!("{verb} {token}")
    }
}

pub(super) fn value_literal(value: &str) -> String {
    literal::quote(&literal::one_line(&literal::cap(value, 80)))
}
